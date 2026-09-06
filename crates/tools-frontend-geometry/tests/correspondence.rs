use tools_frontend_geometry::Tolerance;
use tools_frontend_geometry::correspondence::{ArcKnot, MonotoneArcMap};

fn tolerance() -> Tolerance {
    Tolerance::new(1e-10, 1e-12, 32).unwrap()
}
fn knots(values: &[(f64, f64)]) -> Vec<ArcKnot> {
    values
        .iter()
        .map(|&(source_m, target_m)| ArcKnot { source_m, target_m })
        .collect()
}

#[test]
fn measured_knots_and_endpoints_are_exact() {
    let map =
        MonotoneArcMap::new(knots(&[(0., 0.), (0.1, 0.05), (0.3, 0.15)]), tolerance()).unwrap();
    assert_eq!(map.evaluate(0.).unwrap(), 0.);
    assert_eq!(map.evaluate(0.1).unwrap(), 0.05);
    assert_eq!(map.evaluate(0.3).unwrap(), 0.15);
    assert_eq!(map.inverse(0.15).unwrap(), 0.3);
    assert_eq!(map.knots().len(), 3);
}

#[test]
fn independently_anchored_intervals_have_distinct_ratios() {
    let map =
        MonotoneArcMap::new(knots(&[(0., 0.), (0.1, 0.05), (0.3, 0.25)]), tolerance()).unwrap();
    assert!((map.evaluate(0.05).unwrap() - 0.025).abs() < 1e-15);
    assert!((map.evaluate(0.2).unwrap() - 0.15).abs() < 1e-15);
    for i in 0..=100 {
        let source = 0.3 * i as f64 / 100.;
        assert!((map.inverse(map.evaluate(source).unwrap()).unwrap() - source).abs() < 1e-14);
    }
}

#[test]
fn nonzero_chain_subintervals_are_supported_without_hidden_translation() {
    let map = MonotoneArcMap::new(knots(&[(0.2, 0.4), (0.5, 0.7)]), tolerance()).unwrap();
    assert!((map.evaluate(0.3).unwrap() - 0.5).abs() < 1e-15);
    assert!(map.evaluate(0.1).is_err());
}

#[test]
fn crossing_duplicate_and_zero_length_intervals_reject() {
    for values in [
        vec![],
        vec![(0., 0.)],
        vec![(0., 0.), (0., 0.1)],
        vec![(0., 0.), (0.1, 0.)],
        vec![(0., 0.), (0.2, 0.2), (0.1, 0.3)],
        vec![(0., 0.), (0.1, 0.2), (0.2, 0.1)],
        vec![(-0.1, 0.), (0.1, 0.1)],
        vec![(0., -0.1), (0.1, 0.1)],
        vec![(0., 0.), (1e-12, 0.1)],
    ] {
        assert!(
            MonotoneArcMap::new(knots(&values), tolerance()).is_err(),
            "accepted {values:?}"
        );
    }
}

#[test]
fn query_domain_is_strict_and_never_silently_clamped() {
    let map = MonotoneArcMap::new(knots(&[(0., 0.), (0.3, 0.15)]), tolerance()).unwrap();
    for value in [-1e-15, 0.3 + 1e-15, f64::NAN, f64::INFINITY] {
        assert!(map.evaluate(value).is_err());
    }
    for value in [-1e-15, 0.15 + 1e-15, f64::NAN, f64::NEG_INFINITY] {
        assert!(map.inverse(value).is_err());
    }
}

#[test]
fn nonfinite_knots_and_invalid_tolerances_reject() {
    assert!(MonotoneArcMap::new(knots(&[(0., 0.), (f64::INFINITY, 1.)]), tolerance()).is_err());
    assert!(MonotoneArcMap::new(knots(&[(0., 0.), (1., f64::NAN)]), tolerance()).is_err());
    assert!(
        MonotoneArcMap::new(
            knots(&[(0., 0.), (1., 1.)]),
            Tolerance {
                absolute: 0.,
                ..tolerance()
            }
        )
        .is_err()
    );
}

#[test]
fn finite_extreme_coordinates_never_produce_an_infinite_mapping() {
    let source_start = 9.9792015476736e291;
    let target_start = 5.556863229197532e307;
    let query = f64::from_bits(f64::MAX.to_bits() - 1);
    let limits = Tolerance::new(1e-10, 0., 32).unwrap();
    let map = MonotoneArcMap::new(
        knots(&[(source_start, target_start), (f64::MAX, f64::MAX)]),
        limits,
    )
    .unwrap();
    let value = map.evaluate(query).unwrap();
    assert!(value.is_finite() && value >= target_start && value <= f64::MAX);
    let reverse = MonotoneArcMap::new(
        knots(&[(target_start, source_start), (f64::MAX, f64::MAX)]),
        limits,
    )
    .unwrap();
    let inverse = reverse.inverse(query).unwrap();
    assert!(inverse.is_finite() && inverse >= target_start && inverse <= f64::MAX);
}
