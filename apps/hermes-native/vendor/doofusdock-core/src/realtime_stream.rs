//! Bounded single-producer/single-consumer stream exchange for real-time data paths.
//!
//! The hot-path push/pop methods do not allocate, block, or acquire a mutex. Capacity is fixed
//! at construction through the const generic. `snapshot()` is explicitly a monitoring operation
//! and allocates; it must not be called from a real-time callback.

use serde::{Deserialize, Serialize};
use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

/// Time coordinate for stream data. Rates are part of the coordinate so values are not
/// interpreted in an implicit wall-clock domain.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "clock", rename_all = "snake_case", deny_unknown_fields)]
pub enum StreamClock {
    Samples { index: u64, rate_hz: f64 },
    Frames { index: u64, rate_hz: f64 },
    Beats { beat: f64, beats_per_minute: f64 },
    SimulationTicks { index: u64, rate_hz: f64 },
}

impl StreamClock {
    pub fn validate(self) -> Result<(), String> {
        let (rate, unit) = match self {
            Self::Samples { rate_hz, .. } => (rate_hz, "sample rate"),
            Self::Frames { rate_hz, .. } => (rate_hz, "frame rate"),
            Self::Beats {
                beat,
                beats_per_minute,
            } => {
                if !beat.is_finite() || beat < 0.0 {
                    return Err("Beat clock position must be finite and non-negative.".into());
                }
                (beats_per_minute, "tempo")
            }
            Self::SimulationTicks { rate_hz, .. } => (rate_hz, "simulation tick rate"),
        };
        if !rate.is_finite() || rate <= 0.0 {
            return Err(format!("Stream {unit} must be finite and positive."));
        }
        Ok(())
    }

    pub fn elapsed_seconds(self) -> Result<f64, String> {
        self.validate()?;
        let seconds = match self {
            Self::Samples { index, rate_hz }
            | Self::Frames { index, rate_hz }
            | Self::SimulationTicks { index, rate_hz } => {
                if index > (1_u64 << 53) {
                    return Err(
                        "Stream clock coordinate exceeds the exact f64 integer range.".into(),
                    );
                }
                index as f64 / rate_hz
            }
            Self::Beats {
                beat,
                beats_per_minute,
            } => {
                let (beat_mantissa, beat_exponent) =
                    crate::application_realtime_stream::f64_binary_parts(beat);
                let (tempo_mantissa, tempo_exponent) =
                    crate::application_realtime_stream::f64_binary_parts(beats_per_minute);
                crate::application_realtime_stream::scaled_ratio_to_f64(
                    u128::from(beat_mantissa) * 60,
                    u128::from(tempo_mantissa),
                    beat_exponent - tempo_exponent,
                )
            }
        };
        if !seconds.is_finite() {
            return Err("Stream clock conversion overflowed.".into());
        }
        if matches!(self, Self::Beats { beat, .. } if beat > 0.0) && seconds == 0.0 {
            return Err("Stream clock conversion lost a positive coordinate.".into());
        }
        Ok(seconds)
    }
}

/// One domain value associated with an explicit stream clock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimestampedStreamValue<T> {
    pub clock: StreamClock,
    pub value: T,
}

struct Inner<T, const N: usize> {
    slots: [UnsafeCell<MaybeUninit<T>>; N],
    head: AtomicUsize,
    tail: AtomicUsize,
    producer_alive: AtomicBool,
    consumer_alive: AtomicBool,
}

// SAFETY: each slot is written by the unique producer before publishing `head`, and read by the
// unique consumer after acquiring `head`. A slot is not reused until the consumer publishes its
// new `tail`, which the producer acquires before writing. Endpoints are non-Clone and therefore
// preserve the single-writer/single-reader invariant.
unsafe impl<T: Send, const N: usize> Sync for Inner<T, N> {}

impl<T, const N: usize> Drop for Inner<T, N> {
    fn drop(&mut self) {
        let mut tail = *self.tail.get_mut();
        let head = *self.head.get_mut();
        while tail != head {
            let index = tail % N;
            // SAFETY: after the final Arc is dropped no endpoint can access the slots. Every
            // value in [tail, head) was fully initialized and not yet removed by the consumer.
            unsafe { self.slots[index].get_mut().assume_init_drop() };
            tail = tail.wrapping_add(1);
        }
    }
}

/// Unique producer endpoint. `try_push` is bounded, nonblocking, and allocation-free.
pub struct SpscProducer<T, const N: usize> {
    inner: Arc<Inner<T, N>>,
}

/// Unique consumer endpoint. `try_pop` is bounded, nonblocking, and allocation-free.
pub struct SpscConsumer<T, const N: usize> {
    inner: Arc<Inner<T, N>>,
}

#[derive(Debug, PartialEq)]
pub enum StreamPushError<T> {
    Full(T),
    Disconnected(T),
}

/// Construct a fixed-capacity single-producer/single-consumer channel.
pub fn bounded_spsc<T: Send, const N: usize>()
-> Result<(SpscProducer<T, N>, SpscConsumer<T, N>), String> {
    if N == 0 || N > usize::MAX / 2 {
        return Err("SPSC stream capacity must be within 1..=usize::MAX/2.".into());
    }
    let inner = Arc::new(Inner {
        slots: std::array::from_fn(|_| UnsafeCell::new(MaybeUninit::uninit())),
        head: AtomicUsize::new(0),
        tail: AtomicUsize::new(0),
        producer_alive: AtomicBool::new(true),
        consumer_alive: AtomicBool::new(true),
    });
    Ok((
        SpscProducer {
            inner: inner.clone(),
        },
        SpscConsumer { inner },
    ))
}

impl<T, const N: usize> SpscProducer<T, N> {
    pub fn try_push(&mut self, value: T) -> Result<(), StreamPushError<T>> {
        if !self.inner.consumer_alive.load(Ordering::Acquire) {
            return Err(StreamPushError::Disconnected(value));
        }
        let head = self.inner.head.load(Ordering::Relaxed);
        let tail = self.inner.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) >= N {
            return Err(StreamPushError::Full(value));
        }
        let index = head % N;
        // SAFETY: the producer owns this slot because the consumer's acquired tail shows it is
        // outside the occupied range. Only the unique producer writes to this index.
        unsafe { (*self.inner.slots[index].get()).write(value) };
        self.inner
            .head
            .store(head.wrapping_add(1), Ordering::Release);
        Ok(())
    }

    pub fn remaining_capacity(&self) -> usize {
        let head = self.inner.head.load(Ordering::Relaxed);
        let tail = self.inner.tail.load(Ordering::Acquire);
        N.saturating_sub(head.wrapping_sub(tail))
    }
}

impl<T, const N: usize> Drop for SpscProducer<T, N> {
    fn drop(&mut self) {
        self.inner.producer_alive.store(false, Ordering::Release);
    }
}

impl<T, const N: usize> SpscConsumer<T, N> {
    pub fn try_pop(&mut self) -> Option<T> {
        let tail = self.inner.tail.load(Ordering::Relaxed);
        let head = self.inner.head.load(Ordering::Acquire);
        if tail == head {
            return None;
        }
        let index = tail % N;
        // SAFETY: acquiring head observes the producer's completed initialization. Only the
        // unique consumer reads this slot, then releases it by advancing tail.
        let value = unsafe { (*self.inner.slots[index].get()).assume_init_read() };
        self.inner
            .tail
            .store(tail.wrapping_add(1), Ordering::Release);
        Some(value)
    }

    pub fn is_disconnected(&self) -> bool {
        !self.inner.producer_alive.load(Ordering::Acquire)
    }

    /// Clone a consistent prefix of queued values for diagnostics. This allocates and is not a
    /// real-time operation; exclusive consumer access prevents concurrent slot retirement.
    pub fn snapshot(&self) -> Vec<T>
    where
        T: Clone,
    {
        let tail = self.inner.tail.load(Ordering::Relaxed);
        let head = self.inner.head.load(Ordering::Acquire);
        let queued = head.wrapping_sub(tail);
        (0..queued)
            .map(|offset| {
                let position = tail.wrapping_add(offset);
                let index = position % N;
                // SAFETY: consumer tail is not advanced while this shared borrow exists; the
                // producer therefore cannot reclaim any slot in the captured prefix.
                unsafe { (&*self.inner.slots[index].get()).assume_init_ref().clone() }
            })
            .collect()
    }
}

impl<T, const N: usize> Drop for SpscConsumer<T, N> {
    fn drop(&mut self) {
        self.inner.consumer_alive.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn stream_is_bounded_ordered_snapshotable_and_disconnect_aware() {
        let (mut producer, mut consumer) = bounded_spsc::<u32, 2>().unwrap();
        producer.try_push(10).unwrap();
        producer.try_push(20).unwrap();
        assert_eq!(producer.remaining_capacity(), 0);
        assert_eq!(producer.try_push(30), Err(StreamPushError::Full(30)));
        assert_eq!(consumer.snapshot(), vec![10, 20]);
        assert_eq!(consumer.try_pop(), Some(10));
        producer.try_push(30).unwrap();
        assert_eq!(consumer.try_pop(), Some(20));
        assert_eq!(consumer.try_pop(), Some(30));
        assert_eq!(consumer.try_pop(), None);
        drop(producer);
        assert!(consumer.is_disconnected());
    }

    #[test]
    fn stream_closes_producer_endpoint_and_transfers_concurrently() {
        let (mut producer, mut consumer) = bounded_spsc::<u64, 64>().unwrap();
        let writer = thread::spawn(move || {
            for value in 0..50_000u64 {
                let mut pending = value;
                loop {
                    match producer.try_push(pending) {
                        Ok(()) => break,
                        Err(StreamPushError::Full(returned)) => {
                            pending = returned;
                            thread::yield_now();
                        }
                        Err(StreamPushError::Disconnected(_)) => panic!("consumer disconnected"),
                    }
                }
            }
        });
        for expected in 0..50_000u64 {
            loop {
                if let Some(actual) = consumer.try_pop() {
                    assert_eq!(actual, expected);
                    break;
                }
                thread::yield_now();
            }
        }
        writer.join().unwrap();
        assert!(consumer.is_disconnected());
        assert_eq!(consumer.try_pop(), None);
    }

    #[test]
    fn clocks_validate_and_convert_without_mixing_domains() {
        assert_eq!(
            StreamClock::Samples {
                index: 48_000,
                rate_hz: 48_000.0
            }
            .elapsed_seconds()
            .unwrap(),
            1.0
        );
        assert_eq!(
            StreamClock::Beats {
                beat: 2.0,
                beats_per_minute: 120.0
            }
            .elapsed_seconds()
            .unwrap(),
            1.0
        );
        assert!(
            StreamClock::Frames {
                index: 10,
                rate_hz: 0.0
            }
            .validate()
            .is_err()
        );
        assert!(
            StreamClock::Beats {
                beat: f64::NAN,
                beats_per_minute: 120.0
            }
            .validate()
            .is_err()
        );
        assert!(
            StreamClock::Samples {
                index: (1_u64 << 53) + 1,
                rate_hz: 1.0,
            }
            .elapsed_seconds()
            .unwrap_err()
            .contains("exact f64 integer range")
        );
        let large_beat = StreamClock::Beats {
            beat: 1e307,
            beats_per_minute: 120.0,
        }
        .elapsed_seconds()
        .unwrap();
        assert!((large_beat / 5e306 - 1.0).abs() < 1e-12);
        assert_eq!(
            StreamClock::Beats {
                beat: f64::MAX,
                beats_per_minute: 60.0,
            }
            .elapsed_seconds()
            .unwrap()
            .to_bits(),
            f64::MAX.to_bits()
        );
        let small_beat = StreamClock::Beats {
            beat: 1e-300,
            beats_per_minute: 1e25,
        }
        .elapsed_seconds()
        .unwrap();
        assert_eq!(small_beat.to_bits(), 1);
        assert!(
            StreamClock::Beats {
                beat: 1e-300,
                beats_per_minute: 1e26,
            }
            .elapsed_seconds()
            .unwrap_err()
            .contains("lost a positive coordinate")
        );
    }

    #[test]
    fn explicit_clock_conversion_covers_every_domain_pair() {
        use crate::StreamClockDomain;

        let domains = [
            StreamClockDomain::Samples { rate_hz: 48_000.0 },
            StreamClockDomain::Frames { rate_hz: 60.0 },
            StreamClockDomain::Beats {
                beats_per_minute: 120.0,
            },
            StreamClockDomain::SimulationTicks { rate_hz: 10.0 },
        ];
        let sources = [
            StreamClock::Samples {
                index: 120_000,
                rate_hz: 48_000.0,
            },
            StreamClock::Frames {
                index: 150,
                rate_hz: 60.0,
            },
            StreamClock::Beats {
                beat: 5.0,
                beats_per_minute: 120.0,
            },
            StreamClock::SimulationTicks {
                index: 25,
                rate_hz: 10.0,
            },
        ];

        for source in sources {
            for target in domains {
                let converted = target.convert(source).unwrap();
                assert!(
                    matches!(
                        (target, converted),
                        (
                            StreamClockDomain::Samples { rate_hz: expected },
                            StreamClock::Samples { rate_hz, .. }
                        ) if rate_hz.to_bits() == expected.to_bits()
                    ) || matches!(
                        (target, converted),
                        (
                            StreamClockDomain::Frames { rate_hz: expected },
                            StreamClock::Frames { rate_hz, .. }
                        ) if rate_hz.to_bits() == expected.to_bits()
                    ) || matches!(
                        (target, converted),
                        (
                            StreamClockDomain::SimulationTicks { rate_hz: expected },
                            StreamClock::SimulationTicks { rate_hz, .. }
                        ) if rate_hz.to_bits() == expected.to_bits()
                    ) || matches!(
                        (target, converted),
                        (
                            StreamClockDomain::Beats { beats_per_minute: expected },
                            StreamClock::Beats { beats_per_minute, .. }
                        ) if beats_per_minute.to_bits() == expected.to_bits()
                    ),
                    "conversion must return the requested clock family and rate: {target:?} -> {converted:?}"
                );
                let target_seconds = converted.elapsed_seconds().unwrap();
                let tolerance = match target {
                    StreamClockDomain::Samples { rate_hz }
                    | StreamClockDomain::Frames { rate_hz }
                    | StreamClockDomain::SimulationTicks { rate_hz } => 0.5 / rate_hz + 1e-12,
                    StreamClockDomain::Beats { .. } => 1e-12,
                };
                assert!(
                    (target_seconds - 2.5).abs() <= tolerance,
                    "{source:?} -> {target:?} produced {converted:?} ({target_seconds}s)"
                );
            }
        }
    }

    #[test]
    fn explicit_clock_conversion_rounds_and_guards_precision_and_overflow() {
        use crate::StreamClockDomain;

        let half_sample = StreamClock::Beats {
            beat: 0.25,
            beats_per_minute: 60.0,
        };
        assert_eq!(
            StreamClockDomain::Samples { rate_hz: 2.0 }
                .convert(half_sample)
                .unwrap(),
            StreamClock::Samples {
                index: 1,
                rate_hz: 2.0
            }
        );

        assert_eq!(
            StreamClockDomain::Samples { rate_hz: 24_000.0 }
                .convert(StreamClock::Samples {
                    index: 27,
                    rate_hz: 48_000.0,
                })
                .unwrap(),
            StreamClock::Samples {
                index: 14,
                rate_hz: 24_000.0,
            }
        );
        assert_eq!(
            StreamClockDomain::Samples { rate_hz: 48_000.0 }
                .convert(StreamClock::Frames {
                    index: u64::MAX,
                    rate_hz: 48_000.0,
                })
                .unwrap(),
            StreamClock::Samples {
                index: u64::MAX,
                rate_hz: 48_000.0,
            }
        );
        assert_eq!(
            StreamClockDomain::Frames { rate_hz: 24_000.0 }
                .convert(StreamClock::Samples {
                    index: u64::MAX,
                    rate_hz: 48_000.0,
                })
                .unwrap(),
            StreamClock::Frames {
                index: 1_u64 << 63,
                rate_hz: 24_000.0,
            }
        );
        assert_eq!(
            StreamClockDomain::Beats {
                beats_per_minute: 220.0,
            }
            .convert(StreamClock::Beats {
                beat: 1.0,
                beats_per_minute: 110.0,
            })
            .unwrap(),
            StreamClock::Beats {
                beat: 2.0,
                beats_per_minute: 220.0,
            }
        );
        let near_max_beat = StreamClockDomain::Beats {
            beats_per_minute: 200.0,
        }
        .convert(StreamClock::Beats {
            beat: f64::MAX / 2.0,
            beats_per_minute: 100.0,
        })
        .unwrap();
        assert_eq!(
            near_max_beat,
            StreamClock::Beats {
                beat: f64::MAX,
                beats_per_minute: 200.0,
            }
        );
        let one_ulp_sensitive_beat = StreamClockDomain::Beats {
            beats_per_minute: 200.0,
        }
        .convert(StreamClock::Beats {
            beat: f64::from_bits(2.0_f64.to_bits() - 2),
            beats_per_minute: 100.0,
        })
        .unwrap();
        assert_eq!(
            one_ulp_sensitive_beat,
            StreamClock::Beats {
                beat: f64::from_bits(4.0_f64.to_bits() - 2),
                beats_per_minute: 200.0,
            }
        );
        let rescaled_beat = StreamClockDomain::Beats {
            beats_per_minute: 2e26,
        }
        .convert(StreamClock::Beats {
            beat: 1e-300,
            beats_per_minute: 1e26,
        })
        .unwrap();
        assert!(matches!(
            rescaled_beat,
            StreamClock::Beats { beat, .. } if (beat / 2e-300 - 1.0).abs() < 1e-12
        ));
        let extreme_small_rate = StreamClockDomain::Beats {
            beats_per_minute: f64::from_bits(1),
        }
        .convert(StreamClock::Samples {
            index: 1,
            rate_hz: f64::from_bits(1),
        })
        .unwrap();
        assert!(matches!(
            extreme_small_rate,
            StreamClock::Beats { beat, .. } if (beat - 1.0 / 60.0).abs() < 1e-12
        ));

        let large_exact_source = StreamClock::Samples {
            index: 1_u64 << 53,
            rate_hz: 48_000.0,
        };
        assert_eq!(
            StreamClockDomain::Samples { rate_hz: 48_000.0 }
                .convert(large_exact_source)
                .unwrap(),
            large_exact_source
        );
        let imprecise_source = StreamClock::Samples {
            index: (1_u64 << 53) + 1,
            rate_hz: 48_000.0,
        };
        let imprecise_to_beats = StreamClockDomain::Beats {
            beats_per_minute: 60.0,
        }
        .convert(imprecise_source)
        .unwrap();
        assert!(matches!(
            imprecise_to_beats,
            StreamClock::Beats { beat, .. }
                if (beat - (((1_u64 << 53) + 1) as f64 / 48_000.0)).abs() < 1e-4
        ));
        assert!(
            crate::application_realtime_stream::rounded_scaled_ratio_to_u64(
                u128::from(u64::MAX) * 2 + 1,
                2,
                0,
            )
            .unwrap_err()
            .contains("exceeds u64")
        );
        assert!(
            StreamClockDomain::Samples { rate_hz: f64::MAX }
                .convert(StreamClock::Beats {
                    beat: 1.0,
                    beats_per_minute: 60.0,
                })
                .unwrap_err()
                .contains("exceeds u64")
        );

        assert!(
            StreamClockDomain::Samples { rate_hz: 0.0 }
                .convert(StreamClock::Beats {
                    beat: 1.0,
                    beats_per_minute: 60.0,
                })
                .unwrap_err()
                .contains("finite and positive")
        );
        assert!(
            StreamClockDomain::Samples { rate_hz: 1.0 }
                .convert(StreamClock::Beats {
                    beat: f64::NAN,
                    beats_per_minute: 60.0,
                })
                .unwrap_err()
                .contains("finite and non-negative")
        );
        assert!(
            StreamClock::Beats {
                beat: -0.0,
                beats_per_minute: 60.0,
            }
            .validate()
            .is_ok()
        );
        assert_eq!(
            StreamClockDomain::Beats {
                beats_per_minute: 60.0,
            }
            .convert(StreamClock::Beats {
                beat: -0.0,
                beats_per_minute: 60.0,
            })
            .unwrap(),
            StreamClock::Beats {
                beat: 0.0,
                beats_per_minute: 60.0,
            }
        );
        assert!(
            StreamClockDomain::Samples { rate_hz: 2.0 }
                .convert(StreamClock::Beats {
                    beat: 1e308,
                    beats_per_minute: 60.0,
                })
                .unwrap_err()
                .contains("exceeds u64")
        );

        assert_eq!(
            StreamClockDomain::Samples { rate_hz: 2.0 }
                .convert(StreamClock::Beats {
                    beat: 1e308,
                    beats_per_minute: 1e308,
                })
                .unwrap(),
            StreamClock::Samples {
                index: 120,
                rate_hz: 2.0,
            }
        );
        let lost_positive_beat = StreamClockDomain::Beats {
            beats_per_minute: f64::MAX / 2.0,
        }
        .convert(StreamClock::Beats {
            beat: f64::from_bits(1),
            beats_per_minute: f64::MAX,
        })
        .unwrap_err();
        assert!(
            lost_positive_beat.contains("lost a positive coordinate"),
            "{lost_positive_beat}"
        );
    }

    #[test]
    fn queued_values_are_dropped_when_the_final_endpoint_closes() {
        #[derive(Debug)]
        struct DropSignal(Arc<AtomicUsize>);
        impl Drop for DropSignal {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }
        let dropped = Arc::new(AtomicUsize::new(0));
        let (mut producer, mut consumer) = bounded_spsc::<DropSignal, 2>().unwrap();
        producer.try_push(DropSignal(dropped.clone())).unwrap();
        producer.try_push(DropSignal(dropped.clone())).unwrap();
        drop(consumer.try_pop().unwrap());
        assert_eq!(dropped.load(Ordering::Relaxed), 1);
        drop(consumer);
        drop(producer);
        assert_eq!(dropped.load(Ordering::Relaxed), 2);
    }
}
