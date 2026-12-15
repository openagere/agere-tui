//! The puppy sprite's data: its pose fits the grid, and one round returns to it.

use super::{frames, Puppy, HEIGHT, WIDTH};

#[test]
fn the_pose_has_one_row_per_dot_row_inside_the_grid() {
    let frames = frames();
    assert_eq!(frames.rows.len(), HEIGHT as usize);
    assert!(frames.rows.iter().flatten().all(|x| (0..WIDTH).contains(x)));
}

#[test]
fn every_step_stays_inside_the_grid() {
    for step in &frames().transitions {
        for &(x, y) in step.remove.iter().chain(&step.add) {
            assert!(
                (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y),
                "({x}, {y})"
            );
        }
    }
}

#[test]
fn one_round_ends_on_the_starting_pose_and_rests() {
    let mut puppy = Puppy::default();
    let start = puppy.render();
    for _ in 0..frames().transitions.len() {
        puppy.tick();
    }
    assert_eq!(puppy.render(), start);
    assert!(!puppy.animating());
    assert!(!puppy.tick(), "a finished round rests until restarted");
}

#[test]
fn the_render_is_three_rows_of_eleven_cells() {
    let render = Puppy::default().render();
    let rows: Vec<&str> = render.lines().collect();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row.chars().count() == 11), "{rows:?}");
}
