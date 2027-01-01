//! The whale sprite's data: 11×3 braille cells, and one round returns to the resting pose.

use super::{HEIGHT, Puppy, TOTAL_FRAMES, WIDTH};

#[test]
fn the_grid_matches_the_banner_sprite() {
    assert_eq!(WIDTH, 22);
    assert_eq!(HEIGHT, 12);
}

#[test]
fn one_round_ends_on_the_starting_pose_and_rests() {
    let mut puppy = Puppy::default();
    let start = puppy.render();
    for _ in 0..TOTAL_FRAMES {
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

#[test]
fn the_resting_frame_keeps_its_spout() {
    let render = Puppy::default().render();
    let top = render.lines().next().unwrap_or_default();
    assert_ne!(top.trim(), "", "the resting frame shows the whole spout");
}
