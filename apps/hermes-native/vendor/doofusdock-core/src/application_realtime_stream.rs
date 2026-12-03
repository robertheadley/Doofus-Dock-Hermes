//! Real-time SPSC adapters for validated scalar-float Application IR stream edges.
//!
//! Construction validates the existing graph, port, signal-family, unit, and host clock
//! contracts. Hot-path methods move only a timestamp and `f64`; they do not allocate, block,
//! or acquire a mutex. This adapter is separate from `ApplicationDataFlowStreams`, whose
//! application-level `VecDeque` queues provide configurable lossy backpressure.

use crate::{
    ApplicationIr, DataFlowIntAdapterSpec, DataFlowPortContract, DataFlowPortDirection,
    DataFlowPortSignalContract, DataFlowSignalKind, DataFlowUnitConversion,
    DataFlowUnitConversionSpec, SpscConsumer, SpscProducer, StateValueType, StreamClock,
    StreamPushError, bounded_spsc, validate_data_flow_int_adapters,
    validate_data_flow_port_signal_contracts, validate_data_flow_unit_conversions,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::mem::size_of;

/// Maximum sample count in one callback-safe FloatSeries frame.
pub const MAX_REALTIME_FLOAT_SERIES_FRAME_SAMPLES: usize = 65_536;
/// Maximum total reserved queue storage per FloatSeries stream set.
pub const MAX_REALTIME_FLOAT_SERIES_BUFFER_BYTES: usize = 64 * 1024 * 1024;

/// Clock family and rate bound to one stream edge during host setup.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "clock", rename_all = "snake_case", deny_unknown_fields)]
pub enum StreamClockDomain {
    Samples { rate_hz: f64 },
    Frames { rate_hz: f64 },
    Beats { beats_per_minute: f64 },
    SimulationTicks { rate_hz: f64 },
}

impl StreamClockDomain {
    pub fn validate(self) -> Result<(), String> {
        let rate = match self {
            Self::Samples { rate_hz }
            | Self::Frames { rate_hz }
            | Self::SimulationTicks { rate_hz } => rate_hz,
            Self::Beats { beats_per_minute } => beats_per_minute,
        };
        if !rate.is_finite() || rate <= 0.0 {
            return Err("Realtime stream clock rate must be finite and positive.".into());
        }
        Ok(())
    }

    /// Convert an explicit stream coordinate into this clock domain.
    ///
    /// Discrete sample/frame/tick coordinates round to the nearest integer, with ties away
    /// from zero. Cross-domain conversions to discrete coordinates use exact integer-ratio
    /// arithmetic over the source coordinates and binary rates, preserving the full `u64`
    /// range or rejecting overflow. Continuous beat coordinates use a scaled `f64` result and
    /// reject overflow or positive values lost to underflow. Matching domains/rates return the
    /// original coordinate unchanged. This is an explicit conversion helper; stream adapters
    /// still enforce their configured clock contract and do not convert pushed items implicitly.
    pub fn convert(self, source: StreamClock) -> Result<StreamClock, String> {
        self.validate()?;
        source.validate()?;
        if self.matches(source) {
            if let StreamClock::Beats {
                beat,
                beats_per_minute,
            } = source
                && beat == 0.0
            {
                return Ok(StreamClock::Beats {
                    beat: 0.0,
                    beats_per_minute,
                });
            }
            return Ok(source);
        }

        if let Some((target_family, target_rate)) = self.discrete_rate() {
            let index = match source {
                StreamClock::Samples { index, rate_hz }
                | StreamClock::Frames { index, rate_hz }
                | StreamClock::SimulationTicks { index, rate_hz } => {
                    if target_rate.to_bits() == rate_hz.to_bits() {
                        index
                    } else {
                        let (target_mantissa, target_exponent) = f64_binary_parts(target_rate);
                        let (source_mantissa, source_exponent) = f64_binary_parts(rate_hz);
                        rounded_scaled_ratio_to_u64(
                            u128::from(index) * u128::from(target_mantissa),
                            u128::from(source_mantissa),
                            target_exponent - source_exponent,
                        )?
                    }
                }
                StreamClock::Beats {
                    beat,
                    beats_per_minute,
                } => {
                    let (beat_mantissa, beat_exponent) = f64_binary_parts(beat);
                    let (target_mantissa, target_exponent) = f64_binary_parts(target_rate);
                    let (tempo_mantissa, tempo_exponent) = f64_binary_parts(beats_per_minute);
                    rounded_scaled_ratio_to_u64(
                        u128::from(beat_mantissa) * u128::from(target_mantissa) * 60,
                        u128::from(tempo_mantissa),
                        beat_exponent + target_exponent - tempo_exponent,
                    )?
                }
            };
            return Ok(match target_family {
                DiscreteClockFamily::Samples => StreamClock::Samples {
                    index,
                    rate_hz: target_rate,
                },
                DiscreteClockFamily::Frames => StreamClock::Frames {
                    index,
                    rate_hz: target_rate,
                },
                DiscreteClockFamily::SimulationTicks => StreamClock::SimulationTicks {
                    index,
                    rate_hz: target_rate,
                },
            });
        }

        if let Self::Beats { beats_per_minute } = self {
            let source_is_positive = match source {
                StreamClock::Beats { beat, .. } => beat > 0.0,
                StreamClock::Samples { index, .. }
                | StreamClock::Frames { index, .. }
                | StreamClock::SimulationTicks { index, .. } => index > 0,
            };
            let beat = match source {
                StreamClock::Beats {
                    beat: source_beat,
                    beats_per_minute: source_tempo,
                } => {
                    let (source_mantissa, source_exponent) = f64_binary_parts(source_beat);
                    let (target_tempo_mantissa, target_tempo_exponent) =
                        f64_binary_parts(beats_per_minute);
                    let (source_tempo_mantissa, source_tempo_exponent) =
                        f64_binary_parts(source_tempo);
                    scaled_ratio_to_f64(
                        u128::from(source_mantissa) * u128::from(target_tempo_mantissa),
                        u128::from(source_tempo_mantissa),
                        source_exponent + target_tempo_exponent - source_tempo_exponent,
                    )
                }
                StreamClock::Samples { index, rate_hz }
                | StreamClock::Frames { index, rate_hz }
                | StreamClock::SimulationTicks { index, rate_hz } => {
                    let (rate_mantissa, rate_exponent) = f64_binary_parts(rate_hz);
                    let (tempo_mantissa, tempo_exponent) = f64_binary_parts(beats_per_minute);
                    scaled_ratio_to_f64(
                        u128::from(index) * u128::from(tempo_mantissa),
                        u128::from(rate_mantissa) * 60,
                        tempo_exponent - rate_exponent,
                    )
                }
            };
            if !beat.is_finite() {
                return Err("Beat clock conversion overflowed.".into());
            }
            if beat < 0.0 {
                return Err("Beat clock conversion produced an invalid coordinate.".into());
            }
            if source_is_positive && beat == 0.0 {
                return Err("Beat clock conversion lost a positive coordinate.".into());
            }
            return Ok(StreamClock::Beats {
                beat: if beat == 0.0 { 0.0 } else { beat },
                beats_per_minute,
            });
        }

        Err("Unsupported stream clock conversion.".into())
    }

    fn discrete_rate(self) -> Option<(DiscreteClockFamily, f64)> {
        match self {
            Self::Samples { rate_hz } => Some((DiscreteClockFamily::Samples, rate_hz)),
            Self::Frames { rate_hz } => Some((DiscreteClockFamily::Frames, rate_hz)),
            Self::SimulationTicks { rate_hz } => {
                Some((DiscreteClockFamily::SimulationTicks, rate_hz))
            }
            Self::Beats { .. } => None,
        }
    }

    fn matches(self, clock: StreamClock) -> bool {
        match (self, clock) {
            (Self::Samples { rate_hz: a }, StreamClock::Samples { rate_hz: b, .. })
            | (Self::Frames { rate_hz: a }, StreamClock::Frames { rate_hz: b, .. })
            | (
                Self::SimulationTicks { rate_hz: a },
                StreamClock::SimulationTicks { rate_hz: b, .. },
            ) => a.to_bits() == b.to_bits(),
            (
                Self::Beats {
                    beats_per_minute: a,
                },
                StreamClock::Beats {
                    beats_per_minute: b,
                    ..
                },
            ) => a.to_bits() == b.to_bits(),
            _ => false,
        }
    }
}

#[derive(Clone, Copy)]
enum DiscreteClockFamily {
    Samples,
    Frames,
    SimulationTicks,
}

pub(crate) fn f64_binary_parts(value: f64) -> (u64, i32) {
    let bits = value.to_bits();
    let fraction = bits & ((1_u64 << 52) - 1);
    let exponent = ((bits >> 52) & 0x7ff) as i32;
    if exponent == 0 {
        (fraction, -1074)
    } else {
        ((1_u64 << 52) | fraction, exponent - 1023 - 52)
    }
}

pub(crate) fn scaled_ratio_to_f64(numerator: u128, denominator: u128, binary_exponent: i32) -> f64 {
    if numerator == 0 {
        return 0.0;
    }
    if denominator == 0 {
        return f64::INFINITY;
    }

    let numerator_bits = (128 - numerator.leading_zeros()) as i32;
    let denominator_bits = (128 - denominator.leading_zeros()) as i32;
    let mut ratio_exponent = numerator_bits - denominator_bits;
    let below_candidate_power = if ratio_exponent >= 0 {
        numerator
            < denominator
                .checked_shl(ratio_exponent as u32)
                .unwrap_or(u128::MAX)
    } else {
        numerator
            .checked_shl((-ratio_exponent) as u32)
            .unwrap_or(u128::MAX)
            < denominator
    };
    if below_candidate_power {
        ratio_exponent -= 1;
    }

    let mut exponent = ratio_exponent + binary_exponent;
    if exponent > 1023 {
        return f64::INFINITY;
    }
    if exponent >= -1022 {
        let Some(mut significand) =
            rounded_ratio_to_u128(numerator, denominator, 52 - ratio_exponent)
        else {
            return f64::INFINITY;
        };
        if significand >= (1_u128 << 53) {
            significand >>= 1;
            exponent += 1;
            if exponent > 1023 {
                return f64::INFINITY;
            }
        }
        let exponent_bits = (exponent + 1023) as u64;
        let fraction_bits = (significand as u64) & ((1_u64 << 52) - 1);
        return f64::from_bits((exponent_bits << 52) | fraction_bits);
    }

    let Some(subnormal_units) =
        rounded_ratio_to_u128(numerator, denominator, binary_exponent + 1074)
    else {
        return f64::INFINITY;
    };
    if subnormal_units >= (1_u128 << 52) {
        f64::from_bits(1_u64 << 52)
    } else {
        f64::from_bits(subnormal_units as u64)
    }
}

fn rounded_ratio_to_u128(numerator: u128, denominator: u128, binary_shift: i32) -> Option<u128> {
    if denominator == 0 {
        return None;
    }
    let (scaled_numerator, scaled_denominator) = if binary_shift >= 0 {
        let shift = binary_shift as u32;
        let scaled = numerator.checked_shl(shift)?;
        if (scaled >> shift) != numerator {
            return None;
        }
        (scaled, denominator)
    } else {
        let shift = (-binary_shift) as u32;
        let numerator_bits = 128 - numerator.leading_zeros();
        let denominator_bits = 128 - denominator.leading_zeros();
        if denominator_bits + shift > numerator_bits + 1 {
            return Some(0);
        }
        let scaled = denominator.checked_shl(shift)?;
        if (scaled >> shift) != denominator {
            return None;
        }
        (numerator, scaled)
    };
    let mut quotient = scaled_numerator / scaled_denominator;
    let remainder = scaled_numerator % scaled_denominator;
    let complement = scaled_denominator - remainder;
    if remainder > complement || (remainder == complement && quotient & 1 == 1) {
        quotient = quotient.checked_add(1)?;
    }
    Some(quotient)
}

pub(crate) fn rounded_scaled_ratio_to_u64(
    numerator: u128,
    denominator: u128,
    binary_exponent: i32,
) -> Result<u64, String> {
    if denominator == 0 {
        return Err("Stream clock conversion has an invalid rate.".into());
    }

    let (mut quotient, remainder, rounding_denominator) = if binary_exponent >= 0 {
        let mut quotient = numerator / denominator;
        let mut remainder = numerator % denominator;
        if quotient > u128::from(u64::MAX) {
            return Err("Converted stream coordinate exceeds u64.".into());
        }
        for _ in 0..binary_exponent {
            quotient = quotient
                .checked_mul(2)
                .ok_or_else(|| "Converted stream coordinate exceeds u64.".to_string())?;
            let doubled_remainder = remainder * 2;
            quotient += doubled_remainder / denominator;
            remainder = doubled_remainder % denominator;
            if quotient > u128::from(u64::MAX) {
                return Err("Converted stream coordinate exceeds u64.".into());
            }
        }
        (quotient, remainder, denominator)
    } else {
        let shift = (-binary_exponent) as u32;
        let numerator_bits = 128 - numerator.leading_zeros();
        let denominator_bits = 128 - denominator.leading_zeros();
        if denominator_bits + shift > numerator_bits + 1 {
            return Ok(0);
        }
        let scaled_denominator = denominator
            .checked_shl(shift)
            .filter(|value| *value >> shift == denominator)
            .ok_or_else(|| "Stream clock conversion denominator overflowed.".to_string())?;
        (
            numerator / scaled_denominator,
            numerator % scaled_denominator,
            scaled_denominator,
        )
    };

    if quotient > u128::from(u64::MAX) {
        return Err("Converted stream coordinate exceeds u64.".into());
    }
    // remainder >= ceil(denominator / 2) is an exact ties-away-from-zero test
    // that avoids doubling a potentially large remainder.
    let rounding_threshold = rounding_denominator / 2 + rounding_denominator % 2;
    if remainder >= rounding_threshold {
        quotient = quotient
            .checked_add(1)
            .ok_or_else(|| "Converted stream coordinate exceeds u64.".to_string())?;
    }
    u64::try_from(quotient).map_err(|_| "Converted stream coordinate exceeds u64.".into())
}

/// A scalar Float payload with its explicit coordinate in the configured stream clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimestampedFloat {
    pub clock: StreamClock,
    pub value: f64,
}

/// Failure to enqueue preserves the original item for caller-directed handling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RealtimeFloatPushError {
    NonFiniteValue(TimestampedFloat),
    InvalidClock(TimestampedFloat),
    ClockDomainMismatch(TimestampedFloat),
    ConversionOverflow(TimestampedFloat),
    Full(TimestampedFloat),
    Disconnected(TimestampedFloat),
}

/// Unique producer endpoint for one validated application edge.
pub struct ApplicationRealtimeFloatProducer<const N: usize> {
    channel: SpscProducer<TimestampedFloat, N>,
    clock_domain: StreamClockDomain,
    unit_conversion: Option<DataFlowUnitConversion>,
}

impl<const N: usize> ApplicationRealtimeFloatProducer<N> {
    /// Bounded, nonblocking, allocation-free push. Clock family and rate are setup-bound.
    pub fn try_push(&mut self, item: TimestampedFloat) -> Result<(), RealtimeFloatPushError> {
        if !item.value.is_finite() {
            return Err(RealtimeFloatPushError::NonFiniteValue(item));
        }
        if item.clock.validate().is_err() {
            return Err(RealtimeFloatPushError::InvalidClock(item));
        }
        if !self.clock_domain.matches(item.clock) {
            return Err(RealtimeFloatPushError::ClockDomainMismatch(item));
        }
        let queued_item = if let Some(conversion) = self.unit_conversion {
            let converted = match conversion {
                DataFlowUnitConversion::SecondsToMilliseconds => item.value * 1000.0,
                DataFlowUnitConversion::MillisecondsToSeconds => item.value / 1000.0,
            };
            if !converted.is_finite() {
                return Err(RealtimeFloatPushError::ConversionOverflow(item));
            }
            TimestampedFloat {
                clock: item.clock,
                value: converted,
            }
        } else {
            item
        };
        self.channel
            .try_push(queued_item)
            .map_err(|error| match error {
                StreamPushError::Full(_) => RealtimeFloatPushError::Full(item),
                StreamPushError::Disconnected(_) => RealtimeFloatPushError::Disconnected(item),
            })
    }

    pub fn remaining_capacity(&self) -> usize {
        self.channel.remaining_capacity()
    }
}

/// Unique consumer endpoint for one validated application edge.
pub struct ApplicationRealtimeFloatConsumer<const N: usize> {
    channel: SpscConsumer<TimestampedFloat, N>,
}

impl<const N: usize> ApplicationRealtimeFloatConsumer<N> {
    pub fn try_pop(&mut self) -> Option<TimestampedFloat> {
        self.channel.try_pop()
    }

    pub fn is_disconnected(&self) -> bool {
        self.channel.is_disconnected()
    }
}

/// A scalar Int payload with its explicit coordinate in the configured stream clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimestampedInt {
    pub clock: StreamClock,
    pub value: i64,
}

/// Failure to enqueue preserves the original integer item for caller-directed handling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RealtimeIntPushError {
    InvalidClock(TimestampedInt),
    ClockDomainMismatch(TimestampedInt),
    AdapterOverflow(TimestampedInt),
    Full(TimestampedInt),
    Disconnected(TimestampedInt),
}

/// Unique producer endpoint for one validated sampled Int edge.
pub struct ApplicationRealtimeIntProducer<const N: usize> {
    channel: SpscProducer<TimestampedInt, N>,
    clock_domain: StreamClockDomain,
    affine_adapter: Option<(i64, i64)>,
}

impl<const N: usize> ApplicationRealtimeIntProducer<N> {
    /// Bounded, nonblocking, allocation-free push with exact checked integer arithmetic.
    pub fn try_push(&mut self, item: TimestampedInt) -> Result<(), RealtimeIntPushError> {
        if item.clock.validate().is_err() {
            return Err(RealtimeIntPushError::InvalidClock(item));
        }
        if !self.clock_domain.matches(item.clock) {
            return Err(RealtimeIntPushError::ClockDomainMismatch(item));
        }
        let queued_item = if let Some((scale, offset)) = self.affine_adapter {
            let Some(value) = item
                .value
                .checked_mul(scale)
                .and_then(|scaled| scaled.checked_add(offset))
            else {
                return Err(RealtimeIntPushError::AdapterOverflow(item));
            };
            TimestampedInt {
                clock: item.clock,
                value,
            }
        } else {
            item
        };
        self.channel
            .try_push(queued_item)
            .map_err(|error| match error {
                StreamPushError::Full(_) => RealtimeIntPushError::Full(item),
                StreamPushError::Disconnected(_) => RealtimeIntPushError::Disconnected(item),
            })
    }

    pub fn remaining_capacity(&self) -> usize {
        self.channel.remaining_capacity()
    }
}

/// Unique consumer endpoint for one validated sampled Int edge.
pub struct ApplicationRealtimeIntConsumer<const N: usize> {
    channel: SpscConsumer<TimestampedInt, N>,
}

impl<const N: usize> ApplicationRealtimeIntConsumer<N> {
    pub fn try_pop(&mut self) -> Option<TimestampedInt> {
        self.channel.try_pop()
    }

    pub fn is_disconnected(&self) -> bool {
        self.channel.is_disconnected()
    }
}

/// Fixed-width FloatSeries payload; `clock` identifies the first sample coordinate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimestampedFloatBlock<const M: usize> {
    pub clock: StreamClock,
    pub samples: [f32; M],
}

/// Failure to enqueue preserves the complete source block for caller-directed handling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RealtimeFloatBlockPushError<const M: usize> {
    NonFiniteSample(TimestampedFloatBlock<M>),
    InvalidClock(TimestampedFloatBlock<M>),
    ClockDomainMismatch(TimestampedFloatBlock<M>),
    Full(TimestampedFloatBlock<M>),
    Disconnected(TimestampedFloatBlock<M>),
}

/// Unique producer endpoint for one validated sampled FloatSeries edge.
pub struct ApplicationRealtimeFloatSeriesProducer<const N: usize, const M: usize> {
    channel: SpscProducer<TimestampedFloatBlock<M>, N>,
    clock_domain: StreamClockDomain,
}

impl<const N: usize, const M: usize> ApplicationRealtimeFloatSeriesProducer<N, M> {
    /// Bounded, nonblocking, allocation-free block push.
    pub fn try_push(
        &mut self,
        block: TimestampedFloatBlock<M>,
    ) -> Result<(), RealtimeFloatBlockPushError<M>> {
        if !block.samples.iter().all(|sample| sample.is_finite()) {
            return Err(RealtimeFloatBlockPushError::NonFiniteSample(block));
        }
        if block.clock.validate().is_err() {
            return Err(RealtimeFloatBlockPushError::InvalidClock(block));
        }
        if !self.clock_domain.matches(block.clock) {
            return Err(RealtimeFloatBlockPushError::ClockDomainMismatch(block));
        }
        self.channel.try_push(block).map_err(|error| match error {
            StreamPushError::Full(_) => RealtimeFloatBlockPushError::Full(block),
            StreamPushError::Disconnected(_) => RealtimeFloatBlockPushError::Disconnected(block),
        })
    }

    pub fn remaining_capacity(&self) -> usize {
        self.channel.remaining_capacity()
    }
}

/// Unique consumer endpoint for one validated sampled FloatSeries edge.
pub struct ApplicationRealtimeFloatSeriesConsumer<const N: usize, const M: usize> {
    channel: SpscConsumer<TimestampedFloatBlock<M>, N>,
}

impl<const N: usize, const M: usize> ApplicationRealtimeFloatSeriesConsumer<N, M> {
    pub fn try_pop(&mut self) -> Option<TimestampedFloatBlock<M>> {
        self.channel.try_pop()
    }

    pub fn is_disconnected(&self) -> bool {
        self.channel.is_disconnected()
    }
}

/// Setup-time binding for one existing sampled scalar-Float edge.
#[derive(Clone, Debug, PartialEq)]
pub struct RealtimeFloatEdgeBinding {
    pub edge_id: String,
    pub clock_domain: StreamClockDomain,
}

/// Setup-time binding for one existing sampled scalar-Int edge.
#[derive(Clone, Debug, PartialEq)]
pub struct RealtimeIntEdgeBinding {
    pub edge_id: String,
    pub clock_domain: StreamClockDomain,
}

/// Validated set of callback-safe scalar-Float channels for selected Application IR edges.
///
/// Capacity is fixed for all selected channels by const generic `N`. Producer and consumer
/// endpoints are non-Clone and taken once by edge ID, preserving SPSC ownership.
pub struct ApplicationRealtimeFloatStreams<const N: usize> {
    producers: BTreeMap<String, ApplicationRealtimeFloatProducer<N>>,
    consumers: BTreeMap<String, ApplicationRealtimeFloatConsumer<N>>,
}

/// Validated fixed-block callback-safe channels for selected FloatSeries Application IR edges.
pub struct ApplicationRealtimeFloatSeriesStreams<const N: usize, const M: usize> {
    producers: BTreeMap<String, ApplicationRealtimeFloatSeriesProducer<N, M>>,
    consumers: BTreeMap<String, ApplicationRealtimeFloatSeriesConsumer<N, M>>,
}

/// Validated callback-safe scalar-Int channels for selected Application IR edges.
pub struct ApplicationRealtimeIntStreams<const N: usize> {
    producers: BTreeMap<String, ApplicationRealtimeIntProducer<N>>,
    consumers: BTreeMap<String, ApplicationRealtimeIntConsumer<N>>,
}

impl<const N: usize> ApplicationRealtimeIntStreams<N> {
    pub fn from_ir(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        bindings: &[RealtimeIntEdgeBinding],
    ) -> Result<Self, String> {
        Self::from_ir_with_adapters(ir, port_contracts, signal_contracts, &[], bindings)
    }

    /// Construct selected channels with optional persisted-contract-compatible exact affine maps.
    pub fn from_ir_with_adapters(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        adapters: &[DataFlowIntAdapterSpec],
        bindings: &[RealtimeIntEdgeBinding],
    ) -> Result<Self, String> {
        if N == 0 || N > usize::MAX / 2 {
            return Err("Realtime stream capacity must be within 1..=usize::MAX/2.".into());
        }
        ir.validate()?;
        validate_data_flow_port_signal_contracts(ir, port_contracts, signal_contracts)?;
        validate_data_flow_int_adapters(ir, port_contracts, adapters)?;

        let nodes: BTreeMap<&str, _> = ir
            .data_flow_nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        let edges: BTreeMap<&str, _> = ir
            .data_flow_edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect();
        if edges.len() != ir.data_flow_edges.len() {
            return Err("Realtime Int edges require unique IDs.".into());
        }
        let ports: BTreeMap<(&str, &str, DataFlowPortDirection), &DataFlowPortContract> =
            port_contracts
                .iter()
                .map(|port| {
                    (
                        (port.node_id.as_str(), port.port_id.as_str(), port.direction),
                        port,
                    )
                })
                .collect();
        let signals: BTreeMap<(&str, &str, DataFlowPortDirection), DataFlowSignalKind> =
            signal_contracts
                .iter()
                .map(|signal| {
                    (
                        (
                            signal.node_id.as_str(),
                            signal.port_id.as_str(),
                            signal.direction,
                        ),
                        signal.signal_kind,
                    )
                })
                .collect();
        let adapters: BTreeMap<&str, (i64, i64)> = adapters
            .iter()
            .map(|adapter| (adapter.edge_id.as_str(), (adapter.scale, adapter.offset)))
            .collect();
        let mut seen_edges = BTreeSet::new();
        let mut producer_ports = BTreeSet::new();
        let mut consumer_ports = BTreeSet::new();
        let mut producers = BTreeMap::new();
        let mut consumers = BTreeMap::new();

        for binding in bindings {
            if binding.edge_id.trim().is_empty() || !seen_edges.insert(binding.edge_id.as_str()) {
                return Err(format!(
                    "Invalid or duplicate realtime Int edge '{}'.",
                    binding.edge_id
                ));
            }
            binding.clock_domain.validate()?;
            let edge = edges.get(binding.edge_id.as_str()).ok_or_else(|| {
                format!(
                    "Realtime Int binding references unknown edge '{}'.",
                    binding.edge_id
                )
            })?;
            if edge.value_type != StateValueType::Int {
                return Err(format!(
                    "Realtime Int edge '{}' must carry Int values.",
                    edge.id
                ));
            }
            if edge.target_unit.unwrap_or(edge.unit) != edge.unit {
                return Err(format!(
                    "Realtime Int edge '{}' requires unit conversion outside this adapter.",
                    edge.id
                ));
            }
            for node_id in [&edge.from_node, &edge.to_node] {
                if !nodes
                    .get(node_id.as_str())
                    .is_some_and(|node| node.streaming)
                {
                    return Err(format!(
                        "Realtime Int edge '{}' requires streaming endpoint '{}'.",
                        edge.id, node_id
                    ));
                }
            }
            let output_key = (
                edge.from_node.as_str(),
                edge.from_port.as_str(),
                DataFlowPortDirection::Output,
            );
            let input_key = (
                edge.to_node.as_str(),
                edge.to_port.as_str(),
                DataFlowPortDirection::Input,
            );
            let output = ports.get(&output_key).ok_or_else(|| {
                format!(
                    "Realtime Int edge '{}' requires a declared output port contract.",
                    edge.id
                )
            })?;
            let input = ports.get(&input_key).ok_or_else(|| {
                format!(
                    "Realtime Int edge '{}' requires a declared input port contract.",
                    edge.id
                )
            })?;
            if output.value_type != StateValueType::Int || input.value_type != StateValueType::Int {
                return Err(format!(
                    "Realtime Int edge '{}' requires Int endpoint ports.",
                    edge.id
                ));
            }
            if output.unit != edge.unit || input.unit != edge.unit {
                return Err(format!(
                    "Realtime Int edge '{}' requires endpoint units to match the declared edge unit.",
                    edge.id
                ));
            }
            if signals.get(&output_key) != Some(&DataFlowSignalKind::Sampled)
                || signals.get(&input_key) != Some(&DataFlowSignalKind::Sampled)
            {
                return Err(format!(
                    "Realtime Int edge '{}' requires Sampled signal contracts on both ports.",
                    edge.id
                ));
            }
            if !producer_ports.insert((edge.from_node.as_str(), edge.from_port.as_str()))
                || !consumer_ports.insert((edge.to_node.as_str(), edge.to_port.as_str()))
            {
                return Err(format!(
                    "Realtime Int edge '{}' shares a producer or consumer port with another selected edge.",
                    edge.id
                ));
            }
            let (producer, consumer) = bounded_spsc::<TimestampedInt, N>()?;
            producers.insert(
                binding.edge_id.clone(),
                ApplicationRealtimeIntProducer {
                    channel: producer,
                    clock_domain: binding.clock_domain,
                    affine_adapter: adapters.get(edge.id.as_str()).copied(),
                },
            );
            consumers.insert(
                binding.edge_id.clone(),
                ApplicationRealtimeIntConsumer { channel: consumer },
            );
        }
        Ok(Self {
            producers,
            consumers,
        })
    }

    /// Construct selected channels from persisted sampled-port clock contracts.
    pub fn from_ir_with_clock_contracts(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        clock_contracts: &[crate::DataFlowPortClockContract],
        edge_ids: &[String],
    ) -> Result<Self, String> {
        Self::from_ir_with_clock_contracts_and_adapters(
            ir,
            port_contracts,
            signal_contracts,
            clock_contracts,
            &[],
            edge_ids,
        )
    }

    pub fn from_ir_with_clock_contracts_and_adapters(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        clock_contracts: &[crate::DataFlowPortClockContract],
        adapters: &[DataFlowIntAdapterSpec],
        edge_ids: &[String],
    ) -> Result<Self, String> {
        crate::validate_data_flow_port_clock_contracts(
            ir,
            port_contracts,
            signal_contracts,
            clock_contracts,
        )?;
        let edges: BTreeMap<&str, _> = ir
            .data_flow_edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect();
        let clocks: BTreeMap<(&str, &str, DataFlowPortDirection), StreamClockDomain> =
            clock_contracts
                .iter()
                .map(|contract| {
                    (
                        (
                            contract.node_id.as_str(),
                            contract.port_id.as_str(),
                            contract.direction,
                        ),
                        contract.clock_domain,
                    )
                })
                .collect();
        let mut bindings = Vec::with_capacity(edge_ids.len());
        for edge_id in edge_ids {
            let edge = edges
                .get(edge_id.as_str())
                .ok_or_else(|| format!("Unknown realtime Int edge '{edge_id}'."))?;
            let output_key = (
                edge.from_node.as_str(),
                edge.from_port.as_str(),
                DataFlowPortDirection::Output,
            );
            let input_key = (
                edge.to_node.as_str(),
                edge.to_port.as_str(),
                DataFlowPortDirection::Input,
            );
            let clock_domain = clocks.get(&output_key).ok_or_else(|| {
                format!("Realtime Int edge '{edge_id}' has no output clock contract.")
            })?;
            if clocks.get(&input_key) != Some(clock_domain) {
                return Err(format!(
                    "Realtime Int edge '{edge_id}' requires matching endpoint clock contracts."
                ));
            }
            bindings.push(RealtimeIntEdgeBinding {
                edge_id: edge_id.clone(),
                clock_domain: *clock_domain,
            });
        }
        Self::from_ir_with_adapters(ir, port_contracts, signal_contracts, adapters, &bindings)
    }

    pub fn take_producer(&mut self, edge_id: &str) -> Option<ApplicationRealtimeIntProducer<N>> {
        self.producers.remove(edge_id)
    }

    pub fn take_consumer(&mut self, edge_id: &str) -> Option<ApplicationRealtimeIntConsumer<N>> {
        self.consumers.remove(edge_id)
    }
}

impl<const N: usize> ApplicationRealtimeFloatStreams<N> {
    pub fn from_ir(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        bindings: &[RealtimeFloatEdgeBinding],
    ) -> Result<Self, String> {
        Self::from_ir_with_unit_conversions(ir, port_contracts, signal_contracts, &[], bindings)
    }

    /// Construct selected channels using existing explicit scalar physical-unit conversions.
    pub fn from_ir_with_unit_conversions(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        unit_conversions: &[DataFlowUnitConversionSpec],
        bindings: &[RealtimeFloatEdgeBinding],
    ) -> Result<Self, String> {
        if N == 0 || N > usize::MAX / 2 {
            return Err("Realtime stream capacity must be within 1..=usize::MAX/2.".into());
        }
        ir.validate()?;
        validate_data_flow_port_signal_contracts(ir, port_contracts, signal_contracts)?;
        validate_data_flow_unit_conversions(ir, port_contracts, unit_conversions)?;

        let nodes: BTreeMap<&str, _> = ir
            .data_flow_nodes
            .iter()
            .map(|n| (n.id.as_str(), n))
            .collect();
        let edges: BTreeMap<&str, _> = ir
            .data_flow_edges
            .iter()
            .map(|e| (e.id.as_str(), e))
            .collect();
        if edges.len() != ir.data_flow_edges.len() {
            return Err("Realtime stream edges require unique IDs.".into());
        }
        let ports: BTreeMap<(&str, &str, DataFlowPortDirection), &DataFlowPortContract> =
            port_contracts
                .iter()
                .map(|port| {
                    (
                        (port.node_id.as_str(), port.port_id.as_str(), port.direction),
                        port,
                    )
                })
                .collect();
        let signals: BTreeMap<(&str, &str, DataFlowPortDirection), DataFlowSignalKind> =
            signal_contracts
                .iter()
                .map(|signal| {
                    (
                        (
                            signal.node_id.as_str(),
                            signal.port_id.as_str(),
                            signal.direction,
                        ),
                        signal.signal_kind,
                    )
                })
                .collect();
        let conversions: BTreeMap<&str, DataFlowUnitConversion> = unit_conversions
            .iter()
            .map(|spec| (spec.edge_id.as_str(), spec.conversion))
            .collect();
        let mut seen_edges = BTreeSet::new();
        let mut producer_ports = BTreeSet::new();
        let mut consumer_ports = BTreeSet::new();
        let mut producers = BTreeMap::new();
        let mut consumers = BTreeMap::new();

        for binding in bindings {
            if binding.edge_id.trim().is_empty() || !seen_edges.insert(binding.edge_id.as_str()) {
                return Err(format!(
                    "Invalid or duplicate realtime stream edge '{}'.",
                    binding.edge_id
                ));
            }
            binding.clock_domain.validate()?;
            let edge = edges.get(binding.edge_id.as_str()).ok_or_else(|| {
                format!(
                    "Realtime stream binding references unknown edge '{}'.",
                    binding.edge_id
                )
            })?;
            if edge.value_type != StateValueType::Float {
                return Err(format!(
                    "Realtime stream edge '{}' must carry scalar Float values.",
                    edge.id
                ));
            }
            let target_unit = edge.target_unit.unwrap_or(edge.unit);
            let unit_conversion = conversions.get(edge.id.as_str()).copied();
            if target_unit != edge.unit && unit_conversion.is_none() {
                return Err(format!(
                    "Realtime stream edge '{}' requires unit conversion; convert outside the callback path.",
                    edge.id
                ));
            }
            for node_id in [&edge.from_node, &edge.to_node] {
                if !nodes
                    .get(node_id.as_str())
                    .is_some_and(|node| node.streaming)
                {
                    return Err(format!(
                        "Realtime stream edge '{}' requires streaming endpoint '{}'.",
                        edge.id, node_id
                    ));
                }
            }
            let output_key = (
                edge.from_node.as_str(),
                edge.from_port.as_str(),
                DataFlowPortDirection::Output,
            );
            let input_key = (
                edge.to_node.as_str(),
                edge.to_port.as_str(),
                DataFlowPortDirection::Input,
            );
            let output = ports.get(&output_key).ok_or_else(|| {
                format!(
                    "Realtime stream edge '{}' requires a declared output port contract.",
                    edge.id
                )
            })?;
            let input = ports.get(&input_key).ok_or_else(|| {
                format!(
                    "Realtime stream edge '{}' requires a declared input port contract.",
                    edge.id
                )
            })?;
            if output.value_type != StateValueType::Float
                || input.value_type != StateValueType::Float
            {
                return Err(format!(
                    "Realtime stream edge '{}' requires scalar Float endpoint ports.",
                    edge.id
                ));
            }
            if output.unit != edge.unit || input.unit != target_unit {
                return Err(format!(
                    "Realtime stream edge '{}' requires source/target port units to match the declared edge units.",
                    edge.id
                ));
            }
            if signals.get(&output_key) != Some(&DataFlowSignalKind::Sampled)
                || signals.get(&input_key) != Some(&DataFlowSignalKind::Sampled)
            {
                return Err(format!(
                    "Realtime stream edge '{}' requires Sampled signal contracts on both ports.",
                    edge.id
                ));
            }
            if !producer_ports.insert((edge.from_node.as_str(), edge.from_port.as_str()))
                || !consumer_ports.insert((edge.to_node.as_str(), edge.to_port.as_str()))
            {
                return Err(format!(
                    "Realtime stream edge '{}' shares a producer or consumer port with another selected edge.",
                    edge.id
                ));
            }
            let (producer, consumer) = bounded_spsc::<TimestampedFloat, N>()?;
            producers.insert(
                binding.edge_id.clone(),
                ApplicationRealtimeFloatProducer {
                    channel: producer,
                    clock_domain: binding.clock_domain,
                    unit_conversion,
                },
            );
            consumers.insert(
                binding.edge_id.clone(),
                ApplicationRealtimeFloatConsumer { channel: consumer },
            );
        }
        Ok(Self {
            producers,
            consumers,
        })
    }

    /// Construct selected channels from validated persisted sampled-port clock contracts.
    pub fn from_ir_with_clock_contracts(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        clock_contracts: &[crate::DataFlowPortClockContract],
        edge_ids: &[String],
    ) -> Result<Self, String> {
        Self::from_ir_with_clock_contracts_and_unit_conversions(
            ir,
            port_contracts,
            signal_contracts,
            clock_contracts,
            &[],
            edge_ids,
        )
    }

    /// Construct selected channels from persisted clocks and explicit unit conversions.
    pub fn from_ir_with_clock_contracts_and_unit_conversions(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        clock_contracts: &[crate::DataFlowPortClockContract],
        unit_conversions: &[DataFlowUnitConversionSpec],
        edge_ids: &[String],
    ) -> Result<Self, String> {
        crate::validate_data_flow_port_clock_contracts(
            ir,
            port_contracts,
            signal_contracts,
            clock_contracts,
        )?;
        let edges: BTreeMap<&str, _> = ir
            .data_flow_edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect();
        let clocks: BTreeMap<(&str, &str, DataFlowPortDirection), StreamClockDomain> =
            clock_contracts
                .iter()
                .map(|contract| {
                    (
                        (
                            contract.node_id.as_str(),
                            contract.port_id.as_str(),
                            contract.direction,
                        ),
                        contract.clock_domain,
                    )
                })
                .collect();
        let mut bindings = Vec::with_capacity(edge_ids.len());
        for edge_id in edge_ids {
            let edge = edges
                .get(edge_id.as_str())
                .ok_or_else(|| format!("Unknown realtime stream edge '{edge_id}'."))?;
            let output_key = (
                edge.from_node.as_str(),
                edge.from_port.as_str(),
                DataFlowPortDirection::Output,
            );
            let input_key = (
                edge.to_node.as_str(),
                edge.to_port.as_str(),
                DataFlowPortDirection::Input,
            );
            let clock_domain = clocks.get(&output_key).ok_or_else(|| {
                format!("Realtime stream edge '{edge_id}' has no output clock contract.")
            })?;
            if clocks.get(&input_key) != Some(clock_domain) {
                return Err(format!(
                    "Realtime stream edge '{edge_id}' requires matching endpoint clock contracts."
                ));
            }
            bindings.push(RealtimeFloatEdgeBinding {
                edge_id: edge_id.clone(),
                clock_domain: *clock_domain,
            });
        }
        Self::from_ir_with_unit_conversions(
            ir,
            port_contracts,
            signal_contracts,
            unit_conversions,
            &bindings,
        )
    }

    pub fn take_producer(&mut self, edge_id: &str) -> Option<ApplicationRealtimeFloatProducer<N>> {
        self.producers.remove(edge_id)
    }

    pub fn take_consumer(&mut self, edge_id: &str) -> Option<ApplicationRealtimeFloatConsumer<N>> {
        self.consumers.remove(edge_id)
    }
}

impl<const N: usize, const M: usize> ApplicationRealtimeFloatSeriesStreams<N, M> {
    /// Build selected fixed-width FloatSeries channels from host-supplied clock bindings.
    pub fn from_ir(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        bindings: &[RealtimeFloatEdgeBinding],
    ) -> Result<Self, String> {
        if N == 0 || N > usize::MAX / 2 {
            return Err("Realtime stream capacity must be within 1..=usize::MAX/2.".into());
        }
        if M == 0 || M > MAX_REALTIME_FLOAT_SERIES_FRAME_SAMPLES {
            return Err(format!(
                "Realtime FloatSeries frame width must be within 1..={MAX_REALTIME_FLOAT_SERIES_FRAME_SAMPLES}."
            ));
        }
        let bytes_per_edge = N
            .checked_mul(size_of::<TimestampedFloatBlock<M>>())
            .ok_or_else(|| "Realtime FloatSeries queue storage size overflowed.".to_owned())?;
        let reserved_bytes = bindings
            .len()
            .checked_mul(bytes_per_edge)
            .ok_or_else(|| "Realtime FloatSeries queue storage size overflowed.".to_owned())?;
        if reserved_bytes > MAX_REALTIME_FLOAT_SERIES_BUFFER_BYTES {
            return Err(format!(
                "Realtime FloatSeries queue storage exceeds {MAX_REALTIME_FLOAT_SERIES_BUFFER_BYTES} bytes."
            ));
        }
        ir.validate()?;
        validate_data_flow_port_signal_contracts(ir, port_contracts, signal_contracts)?;

        let nodes: BTreeMap<&str, _> = ir
            .data_flow_nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        let edges: BTreeMap<&str, _> = ir
            .data_flow_edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect();
        if edges.len() != ir.data_flow_edges.len() {
            return Err("Realtime stream edges require unique IDs.".into());
        }
        let ports: BTreeMap<(&str, &str, DataFlowPortDirection), &DataFlowPortContract> =
            port_contracts
                .iter()
                .map(|port| {
                    (
                        (port.node_id.as_str(), port.port_id.as_str(), port.direction),
                        port,
                    )
                })
                .collect();
        let signals: BTreeMap<(&str, &str, DataFlowPortDirection), DataFlowSignalKind> =
            signal_contracts
                .iter()
                .map(|signal| {
                    (
                        (
                            signal.node_id.as_str(),
                            signal.port_id.as_str(),
                            signal.direction,
                        ),
                        signal.signal_kind,
                    )
                })
                .collect();
        let mut seen_edges = BTreeSet::new();
        let mut producer_ports = BTreeSet::new();
        let mut consumer_ports = BTreeSet::new();
        let mut producers = BTreeMap::new();
        let mut consumers = BTreeMap::new();

        for binding in bindings {
            if binding.edge_id.trim().is_empty() || !seen_edges.insert(binding.edge_id.as_str()) {
                return Err(format!(
                    "Invalid or duplicate realtime FloatSeries edge '{}'.",
                    binding.edge_id
                ));
            }
            binding.clock_domain.validate()?;
            let edge = edges.get(binding.edge_id.as_str()).ok_or_else(|| {
                format!(
                    "Realtime FloatSeries binding references unknown edge '{}'.",
                    binding.edge_id
                )
            })?;
            if edge.value_type != StateValueType::FloatSeries {
                return Err(format!(
                    "Realtime FloatSeries edge '{}' must carry FloatSeries values.",
                    edge.id
                ));
            }
            let target_unit = edge.target_unit.unwrap_or(edge.unit);
            if target_unit != edge.unit {
                return Err(format!(
                    "Realtime FloatSeries edge '{}' requires unit conversion outside this adapter.",
                    edge.id
                ));
            }
            for node_id in [&edge.from_node, &edge.to_node] {
                if !nodes
                    .get(node_id.as_str())
                    .is_some_and(|node| node.streaming)
                {
                    return Err(format!(
                        "Realtime FloatSeries edge '{}' requires streaming endpoint '{}'.",
                        edge.id, node_id
                    ));
                }
            }
            let output_key = (
                edge.from_node.as_str(),
                edge.from_port.as_str(),
                DataFlowPortDirection::Output,
            );
            let input_key = (
                edge.to_node.as_str(),
                edge.to_port.as_str(),
                DataFlowPortDirection::Input,
            );
            let output = ports.get(&output_key).ok_or_else(|| {
                format!(
                    "Realtime FloatSeries edge '{}' requires a declared output port contract.",
                    edge.id
                )
            })?;
            let input = ports.get(&input_key).ok_or_else(|| {
                format!(
                    "Realtime FloatSeries edge '{}' requires a declared input port contract.",
                    edge.id
                )
            })?;
            if output.value_type != StateValueType::FloatSeries
                || input.value_type != StateValueType::FloatSeries
            {
                return Err(format!(
                    "Realtime FloatSeries edge '{}' requires FloatSeries endpoint ports.",
                    edge.id
                ));
            }
            if output.unit != edge.unit || input.unit != target_unit {
                return Err(format!(
                    "Realtime FloatSeries edge '{}' requires endpoint units to match the declared edge units.",
                    edge.id
                ));
            }
            if signals.get(&output_key) != Some(&DataFlowSignalKind::Sampled)
                || signals.get(&input_key) != Some(&DataFlowSignalKind::Sampled)
            {
                return Err(format!(
                    "Realtime FloatSeries edge '{}' requires Sampled signal contracts on both ports.",
                    edge.id
                ));
            }
            if !producer_ports.insert((edge.from_node.as_str(), edge.from_port.as_str()))
                || !consumer_ports.insert((edge.to_node.as_str(), edge.to_port.as_str()))
            {
                return Err(format!(
                    "Realtime FloatSeries edge '{}' shares a producer or consumer port with another selected edge.",
                    edge.id
                ));
            }
            let (producer, consumer) = bounded_spsc::<TimestampedFloatBlock<M>, N>()?;
            producers.insert(
                binding.edge_id.clone(),
                ApplicationRealtimeFloatSeriesProducer {
                    channel: producer,
                    clock_domain: binding.clock_domain,
                },
            );
            consumers.insert(
                binding.edge_id.clone(),
                ApplicationRealtimeFloatSeriesConsumer { channel: consumer },
            );
        }
        Ok(Self {
            producers,
            consumers,
        })
    }

    /// Build selected bounded FloatSeries channels declared as Frame signals.
    /// Frame contracts require a matching frame clock; payload blocks remain fixed-size arrays.
    pub fn from_ir_frames(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        bindings: &[RealtimeFloatEdgeBinding],
    ) -> Result<Self, String> {
        validate_frame_signal_bindings(ir, port_contracts, signal_contracts, bindings)?;
        let sampled_signals = signal_contracts
            .iter()
            .cloned()
            .map(|mut signal| {
                if signal.signal_kind == DataFlowSignalKind::Frame {
                    signal.signal_kind = DataFlowSignalKind::Sampled;
                }
                signal
            })
            .collect::<Vec<_>>();
        Self::from_ir(ir, port_contracts, &sampled_signals, bindings)
    }

    /// Build selected channels from persisted sampled-port clock contracts.
    pub fn from_ir_with_clock_contracts(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        clock_contracts: &[crate::DataFlowPortClockContract],
        edge_ids: &[String],
    ) -> Result<Self, String> {
        crate::validate_data_flow_port_clock_contracts(
            ir,
            port_contracts,
            signal_contracts,
            clock_contracts,
        )?;
        let edges: BTreeMap<&str, _> = ir
            .data_flow_edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect();
        let clocks: BTreeMap<(&str, &str, DataFlowPortDirection), StreamClockDomain> =
            clock_contracts
                .iter()
                .map(|contract| {
                    (
                        (
                            contract.node_id.as_str(),
                            contract.port_id.as_str(),
                            contract.direction,
                        ),
                        contract.clock_domain,
                    )
                })
                .collect();
        let mut bindings = Vec::with_capacity(edge_ids.len());
        for edge_id in edge_ids {
            let edge = edges
                .get(edge_id.as_str())
                .ok_or_else(|| format!("Unknown realtime FloatSeries edge '{edge_id}'."))?;
            let output_key = (
                edge.from_node.as_str(),
                edge.from_port.as_str(),
                DataFlowPortDirection::Output,
            );
            let input_key = (
                edge.to_node.as_str(),
                edge.to_port.as_str(),
                DataFlowPortDirection::Input,
            );
            let clock_domain = clocks.get(&output_key).ok_or_else(|| {
                format!("Realtime FloatSeries edge '{edge_id}' has no output clock contract.")
            })?;
            if clocks.get(&input_key) != Some(clock_domain) {
                return Err(format!(
                    "Realtime FloatSeries edge '{edge_id}' requires matching endpoint clocks."
                ));
            }
            bindings.push(RealtimeFloatEdgeBinding {
                edge_id: edge_id.clone(),
                clock_domain: *clock_domain,
            });
        }
        Self::from_ir(ir, port_contracts, signal_contracts, &bindings)
    }

    /// Build Frame channels using persisted Frame signal and frame-clock contracts.
    pub fn from_ir_frames_with_clock_contracts(
        ir: &ApplicationIr,
        port_contracts: &[DataFlowPortContract],
        signal_contracts: &[DataFlowPortSignalContract],
        clock_contracts: &[crate::DataFlowPortClockContract],
        edge_ids: &[String],
    ) -> Result<Self, String> {
        crate::validate_data_flow_port_clock_contracts(
            ir,
            port_contracts,
            signal_contracts,
            clock_contracts,
        )?;
        let edges: BTreeMap<&str, _> = ir
            .data_flow_edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect();
        let clocks: BTreeMap<(&str, &str, DataFlowPortDirection), StreamClockDomain> =
            clock_contracts
                .iter()
                .map(|contract| {
                    (
                        (
                            contract.node_id.as_str(),
                            contract.port_id.as_str(),
                            contract.direction,
                        ),
                        contract.clock_domain,
                    )
                })
                .collect();
        let mut bindings = Vec::with_capacity(edge_ids.len());
        for edge_id in edge_ids {
            let edge = edges
                .get(edge_id.as_str())
                .ok_or_else(|| format!("Unknown realtime FloatSeries frame edge '{edge_id}'."))?;
            let output_key = (
                edge.from_node.as_str(),
                edge.from_port.as_str(),
                DataFlowPortDirection::Output,
            );
            let input_key = (
                edge.to_node.as_str(),
                edge.to_port.as_str(),
                DataFlowPortDirection::Input,
            );
            let clock_domain = clocks.get(&output_key).ok_or_else(|| {
                format!("Realtime FloatSeries frame edge '{edge_id}' has no output clock contract.")
            })?;
            if clocks.get(&input_key) != Some(clock_domain)
                || !matches!(clock_domain, StreamClockDomain::Frames { .. })
            {
                return Err(format!(
                    "Realtime FloatSeries frame edge '{edge_id}' requires matching frame-clock contracts."
                ));
            }
            bindings.push(RealtimeFloatEdgeBinding {
                edge_id: edge_id.clone(),
                clock_domain: *clock_domain,
            });
        }
        Self::from_ir_frames(ir, port_contracts, signal_contracts, &bindings)
    }

    pub fn take_producer(
        &mut self,
        edge_id: &str,
    ) -> Option<ApplicationRealtimeFloatSeriesProducer<N, M>> {
        self.producers.remove(edge_id)
    }

    pub fn take_consumer(
        &mut self,
        edge_id: &str,
    ) -> Option<ApplicationRealtimeFloatSeriesConsumer<N, M>> {
        self.consumers.remove(edge_id)
    }
}

fn validate_frame_signal_bindings(
    ir: &ApplicationIr,
    port_contracts: &[DataFlowPortContract],
    signal_contracts: &[DataFlowPortSignalContract],
    bindings: &[RealtimeFloatEdgeBinding],
) -> Result<(), String> {
    validate_data_flow_port_signal_contracts(ir, port_contracts, signal_contracts)?;
    let edges: BTreeMap<&str, _> = ir
        .data_flow_edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge))
        .collect();
    let signals: BTreeMap<(&str, &str, DataFlowPortDirection), DataFlowSignalKind> =
        signal_contracts
            .iter()
            .map(|signal| {
                (
                    (
                        signal.node_id.as_str(),
                        signal.port_id.as_str(),
                        signal.direction,
                    ),
                    signal.signal_kind,
                )
            })
            .collect();
    let mut seen_edges = BTreeSet::new();
    for binding in bindings {
        if binding.edge_id.trim().is_empty() || !seen_edges.insert(binding.edge_id.as_str()) {
            return Err(format!(
                "Invalid or duplicate realtime FloatSeries frame edge '{}'.",
                binding.edge_id
            ));
        }
        if !matches!(binding.clock_domain, StreamClockDomain::Frames { .. }) {
            return Err(format!(
                "Realtime FloatSeries frame edge '{}' requires a Frames clock domain.",
                binding.edge_id
            ));
        }
        let edge = edges.get(binding.edge_id.as_str()).ok_or_else(|| {
            format!(
                "Realtime FloatSeries frame binding references unknown edge '{}'.",
                binding.edge_id
            )
        })?;
        let output = (
            edge.from_node.as_str(),
            edge.from_port.as_str(),
            DataFlowPortDirection::Output,
        );
        let input = (
            edge.to_node.as_str(),
            edge.to_port.as_str(),
            DataFlowPortDirection::Input,
        );
        if signals.get(&output) != Some(&DataFlowSignalKind::Frame)
            || signals.get(&input) != Some(&DataFlowSignalKind::Frame)
        {
            return Err(format!(
                "Realtime FloatSeries frame edge '{}' requires Frame signal contracts on both ports.",
                edge.id
            ));
        }
    }
    Ok(())
}
