use std::f64::consts::FRAC_PI_2;

use veehiicuul::collision::{Edges, Footprint, meet};

#[test]
fn segments_meet_when_they_cross_touch_or_overlap() {
    let across = [[0.0, 0.0], [2.0, 2.0]];
    for (other, meets) in [
        ([[0.0, 2.0], [2.0, 0.0]], true),
        ([[2.0, 2.0], [3.0, 0.0]], true),
        ([[1.0, 1.0], [3.0, 0.0]], true),
        ([[1.0, 1.0], [3.0, 3.0]], true),
        ([[2.5, 2.5], [3.0, 3.0]], false),
        ([[1.0, 0.0], [3.0, 2.0]], false),
        ([[0.0, 2.0], [0.9, 1.1]], false),
    ] {
        assert_eq!(meet(across, other), meets, "{other:?}");
        assert_eq!(meet(other, across), meets, "{other:?} the other way");
    }
}

#[test]
fn a_footprint_is_its_sides_or_a_model_s_rectangle() {
    let footprint = Footprint::from_sides(1.5, 1.25, 3.0, 2.0);
    assert_eq!((footprint.min, footprint.max), ([-1.25, -2.0], [1.5, 3.0]));
    let model = Footprint::of_model(&[[-1.0, 5.0, -3.0], [2.0, 0.0, 4.0], [0.0, -1.0, 0.0]]);
    assert_eq!((model.min, model.max), ([-1.0, -3.0], [2.0, 4.0]));
}

fn square() -> Edges {
    Edges::new(&[&[[-10.0, -10.0], [10.0, -10.0], [10.0, 10.0], [-10.0, 10.0]]])
}

const FOOTPRINT: Footprint = Footprint {
    min: [-1.0, -2.0],
    max: [1.0, 2.0],
};

#[test]
fn a_car_touches_an_edge_that_a_side_meets() {
    let edges = square();
    assert_eq!(edges.len(), 4);
    assert!(!edges.touch(&FOOTPRINT, [0.0, 0.0], 0.0));
    // Its front is 2 ahead, and the edge is at Z = 10.
    assert!(!edges.touch(&FOOTPRINT, [0.0, 7.99], 0.0));
    assert!(edges.touch(&FOOTPRINT, [0.0, 8.0], 0.0));
    // Turned toward +X, it's 2 long along Z.
    assert!(!edges.touch(&FOOTPRINT, [0.0, 8.5], FRAC_PI_2));
    assert!(edges.touch(&FOOTPRINT, [8.5, 0.0], FRAC_PI_2));
    assert!(edges.touch(&FOOTPRINT, [9.5, 9.5], 0.785));
    assert!(!edges.touch(&FOOTPRINT, [0.0, 20.0], 0.0));
}
