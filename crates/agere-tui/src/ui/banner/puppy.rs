//! Animated swimming whale: a bobbing body, a waving tail fluke and a water spout.

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::f32::consts::TAU;
use std::time::Duration;

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::ui::{braille_renderer, theme};

/// The sprite's dot grid: 22×12 dots pack into 11×3 braille cells.
pub const WIDTH: i16 = 22;
pub const HEIGHT: i16 = 12;
pub const FRAME_INTERVAL: Duration = Duration::from_millis(110);

/// Frames per round: two tail waves and two spouts, about 2.64 s.
pub(crate) const TOTAL_FRAMES: usize = 24;

/// Spout phases that make frame 0 the fullest one, so the resting banner keeps its fountain.
const SPOUT_LEAD: usize = 5;

/// The animated whale: one round plays from the resting pose back to it, then rests.
pub struct Puppy {
    frame: usize,
    animating: bool,
}

impl Default for Puppy {
    fn default() -> Self {
        Self {
            frame: 0,
            animating: true,
        }
    }
}

impl Puppy {
    /// Replay a full round, e.g. on a click; one already playing is left to finish.
    pub fn restart(&mut self) {
        self.animating = true;
    }

    /// Whether a round is playing.
    pub fn animating(&self) -> bool {
        self.animating
    }

    /// Advance one frame; a rest skips the tick. Returns whether the visible dots changed.
    pub fn tick(&mut self) -> bool {
        if !self.animating {
            return false;
        }
        self.frame = (self.frame + 1) % TOTAL_FRAMES;
        self.animating = self.frame != 0;
        true
    }

    /// Advance one frame, looping rounds endlessly (used by the setup wizard).
    pub fn spin(&mut self) -> bool {
        self.restart();
        self.tick()
    }

    /// The current frame as a braille grid (`\n`-joined rows).
    pub fn render(&self) -> String {
        let dots = whale_dots(self.frame);
        braille_renderer::render_braille(&dots, WIDTH, HEIGHT)
    }

    /// The frame's rows in the brand orange gradient, padded to `pad_cols` cells.
    pub fn render_gradient_lines(&self, pad_cols: usize) -> Vec<Line<'static>> {
        self.render()
            .lines()
            .enumerate()
            .map(|(row, text)| {
                Line::from(Span::styled(
                    format!("{text:<pad_cols$}"),
                    row_gradient_style(row),
                ))
            })
            .collect()
    }
}

/// The brand orange gradient, top row lightest, from the `theme::fixed` tokens.
pub fn row_gradient_style(row: usize) -> Style {
    let color = match row {
        0 => theme::fixed::ORANGE_LIGHT,
        1 => theme::fixed::ORANGE,
        _ => theme::fixed::ORANGE_DARK,
    };
    Style::default().fg(color)
}

fn add_dot(dots: &mut HashSet<(i16, i16)>, x: f32, y: f32) {
    let (ix, iy) = (x.round() as i16, y.round() as i16);
    if (0..WIDTH).contains(&ix) && (0..HEIGHT).contains(&iy) {
        dots.insert((ix, iy));
    }
}

fn draw_line(dots: &mut HashSet<(i16, i16)>, x0: i16, y0: i16, x1: i16, y1: i16) {
    let (dx, dy) = ((x1 - x0) as f32, (y1 - y0) as f32);
    let steps = (dx.abs().max(dy.abs()).max(1.0) * 2.0) as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        add_dot(dots, x0 as f32 + dx * t, y0 as f32 + dy * t);
    }
}

fn whale_dots(frame: usize) -> HashSet<(i16, i16)> {
    let mut dots = HashSet::with_capacity(96);
    let ph = (frame as f32 / TOTAL_FRAMES as f32) * TAU;
    let bob = (ph.sin() * 0.7).round() as i16;

    // Rounded body (x 4..=15, y 5..=9) with the eye cut out at (7, 6).
    for y in 5..=9_i16 {
        let (x0, x1) = if y == 5 || y == 9 { (6, 14) } else { (4, 15) };
        for x in x0..=x1 {
            if x != 7 || y != 6 {
                add_dot(&mut dots, x as f32, (y + bob) as f32);
            }
        }
    }

    // Waving tail fluke on the right (x 15..=20).
    let tail_lift = ((ph * 2.0).sin() * 1.3).round() as i16;
    draw_line(&mut dots, 15, 7 + bob, 18, 7 + bob + tail_lift);
    draw_line(&mut dots, 18, 7 + bob + tail_lift, 20, 5 + bob + tail_lift);
    draw_line(&mut dots, 18, 7 + bob + tail_lift, 20, 9 + bob + tail_lift);

    // Symmetrical spout above the head (x 6..=12, y 1..=4). The phase leads so the
    // resting frame 0 shows the whole spout and the cycle still loops without a jump.
    let spout_phase = ((frame + SPOUT_LEAD) % 12) as i16;
    if spout_phase < 8 {
        let top_y = (5 - spout_phase).max(1);
        for y in top_y..=4 {
            add_dot(&mut dots, 9.0, (y + bob) as f32);
        }
        if spout_phase >= 3 {
            for x in [7, 8, 10, 11] {
                add_dot(&mut dots, x as f32, (1 + bob) as f32);
            }
        }
        if spout_phase >= 5 {
            add_dot(&mut dots, 6.0, (2 + bob) as f32);
            add_dot(&mut dots, 12.0, (2 + bob) as f32);
        }
    }

    dots
}
