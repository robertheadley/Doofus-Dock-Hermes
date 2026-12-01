//! Shared bounded scalar-curve primitives used by automation and presentation.

/// Validate normalized cubic Bezier easing handles.
///
/// Both control points must stay in the unit square and the x handles must be ordered, which
/// keeps the curve bounded and its input mapping monotonic.
pub fn validate_cubic_bezier_controls(x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), String> {
    if ![x1, y1, x2, y2]
        .iter()
        .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
    {
        return Err(
            "Cubic Bezier controls must be finite and within the normalized unit square.".into(),
        );
    }
    if x1 > x2 {
        return Err("Cubic Bezier input handles must be ordered by x.".into());
    }
    Ok(())
}

/// Sample cubic smoothstep with zero slope at both endpoints.
pub fn sample_smoothstep(t: f64) -> f64 {
    if !t.is_finite() {
        return t;
    }
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Validate normalized cubic-Hermite tangents by checking their equivalent Bezier handles.
pub fn validate_cubic_hermite_tangents(
    start: f64,
    end: f64,
    tangent_start: f64,
    tangent_end: f64,
) -> Result<(), String> {
    if ![start, end, tangent_start, tangent_end]
        .iter()
        .all(|value| value.is_finite())
        || !(0.0..=1.0).contains(&start)
        || !(0.0..=1.0).contains(&end)
    {
        return Err(
            "Cubic Hermite values and tangents must be finite, with normalized endpoints.".into(),
        );
    }
    let handle_start = start + tangent_start / 3.0;
    let handle_end = end - tangent_end / 3.0;
    if !(0.0..=1.0).contains(&handle_start) || !(0.0..=1.0).contains(&handle_end) {
        return Err(
            "Cubic Hermite tangent handles must remain inside the normalized value range.".into(),
        );
    }
    Ok(())
}

/// Sample a cubic Hermite segment with tangents measured per unit segment progress.
///
/// The validator checks equivalent Bezier handles so the entire cubic remains bounded in the
/// normalized value range. Invalid handles fall back to the connecting linear segment.
pub fn sample_cubic_hermite(
    start: f64,
    end: f64,
    tangent_start: f64,
    tangent_end: f64,
    t: f64,
) -> f64 {
    if !t.is_finite() {
        return t;
    }
    if validate_cubic_hermite_tangents(start, end, tangent_start, tangent_end).is_err() {
        return start + (end - start) * t.clamp(0.0, 1.0);
    }
    let t = t.clamp(0.0, 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    let value = (2.0 * t3 - 3.0 * t2 + 1.0) * start
        + (t3 - 2.0 * t2 + t) * tangent_start
        + (-2.0 * t3 + 3.0 * t2) * end
        + (t3 - t2) * tangent_end;
    value.clamp(0.0, 1.0)
}

/// Sample a normalized cubic Bezier easing curve at an input fraction.
///
/// The input fraction is the curve's x coordinate, so this solves for the Bezier parameter with
/// bounded bisection before evaluating y. Invalid handles fall back to linear progress; callers
/// which accept authored data should call [`validate_cubic_bezier_controls`] first.
pub fn sample_cubic_bezier(t: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    if !t.is_finite() {
        return t;
    }
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    if validate_cubic_bezier_controls(x1, y1, x2, y2).is_err() {
        return t;
    }

    let coordinate = |u: f64, a: f64, b: f64| {
        let v = 1.0 - u;
        3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u
    };
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..32 {
        let mid = (low + high) * 0.5;
        if coordinate(mid, x1, x2) < t {
            low = mid;
        } else {
            high = mid;
        }
    }
    coordinate((low + high) * 0.5, y1, y2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_bezier_sampling_is_bounded_monotonic_and_exact_at_endpoints() {
        let controls = (0.25, 0.1, 0.25, 1.0);
        validate_cubic_bezier_controls(controls.0, controls.1, controls.2, controls.3).unwrap();
        assert_eq!(
            sample_cubic_bezier(0.0, controls.0, controls.1, controls.2, controls.3),
            0.0
        );
        assert_eq!(
            sample_cubic_bezier(1.0, controls.0, controls.1, controls.2, controls.3),
            1.0
        );
        let values: Vec<_> = (0..=100)
            .map(|step| {
                sample_cubic_bezier(
                    step as f64 / 100.0,
                    controls.0,
                    controls.1,
                    controls.2,
                    controls.3,
                )
            })
            .collect();
        assert!(values.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(values.iter().all(|value| (0.0..=1.0).contains(value)));
    }

    #[test]
    fn cubic_bezier_rejects_unordered_or_unbounded_controls() {
        assert!(validate_cubic_bezier_controls(0.8, 0.2, 0.2, 0.8).is_err());
        assert!(validate_cubic_bezier_controls(0.2, -0.1, 0.8, 0.8).is_err());
        assert_eq!(sample_cubic_bezier(0.3, 0.8, 0.2, 0.2, 0.8), 0.3);
    }

    #[test]
    fn cubic_hermite_tangent_handles_remain_bounded() {
        validate_cubic_hermite_tangents(0.2, 0.8, 1.0, -0.5).unwrap();
        assert!(validate_cubic_hermite_tangents(0.2, 0.8, 3.0, 0.0).is_err());
        assert!(validate_cubic_hermite_tangents(0.2, 0.8, 0.0, -3.0).is_err());
        let start = sample_cubic_hermite(0.2, 0.8, 1.0, -0.5, 0.0);
        let end = sample_cubic_hermite(0.2, 0.8, 1.0, -0.5, 1.0);
        assert_eq!(start, 0.2);
        assert_eq!(end, 0.8);
        let samples: Vec<_> = (0..=100)
            .map(|step| sample_cubic_hermite(0.2, 0.8, 1.0, -0.5, step as f64 / 100.0))
            .collect();
        assert!(samples.iter().all(|value| (0.0..=1.0).contains(value)));
    }
}
