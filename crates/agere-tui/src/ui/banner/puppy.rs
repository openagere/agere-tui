//! The animated braille puppy: one round per start or click, or looped as a spinner.
//!
//! `puppy/frames.data` holds the sitting puppy's starting pose and one round of steps:
//! a blink, two tail wags, the tongue out, a perked ear, and a blink back to the pose.

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Duration;

use crate::ui::braille_renderer;

const FRAMES: &str = include_str!("puppy/frames.data");

/// The sprite's dot grid: 22×12 dots pack into 11×3 braille cells.
pub const WIDTH: i16 = 22;
pub const HEIGHT: i16 = 12;
pub const FRAME_INTERVAL: Duration = Duration::from_millis(160);

/// The animated puppy state: one round plays from the starting pose back to it.
pub struct Puppy {
    dots: HashSet<(i16, i16)>,
    transition_index: usize,
    /// Whether a round is playing; a finished round rests until restarted.
    animating: bool,
}

impl Default for Puppy {
    fn default() -> Self {
        let mut dots = HashSet::new();
        for (y, row) in frames().rows.iter().enumerate() {
            for &x in row {
                dots.insert((x, y as i16));
            }
        }
        Self {
            dots,
            transition_index: 0,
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

    /// Advance one frame; a rest skips the tick. Returns whether the dots changed.
    pub fn tick(&mut self) -> bool {
        if !self.animating {
            return false;
        }
        let transitions = &frames().transitions;
        let transition = &transitions[self.transition_index];
        let mut changed = false;
        for dot in &transition.remove {
            changed |= self.dots.remove(dot);
        }
        for &dot in &transition.add {
            changed |= self.dots.insert(dot);
        }
        self.transition_index = (self.transition_index + 1) % transitions.len();
        self.animating = self.transition_index != 0;
        changed
    }

    /// Advance one frame, looping rounds endlessly.
    pub fn spin(&mut self) -> bool {
        self.restart();
        self.tick()
    }

    /// The current frame as a braille grid (`\n`-joined rows).
    pub fn render(&self) -> String {
        braille_renderer::render_braille(&self.dots, WIDTH, HEIGHT)
    }
}

/// One animation step: the dots to clear, then the dots to set.
struct Transition {
    remove: Vec<(i16, i16)>,
    add: Vec<(i16, i16)>,
}

/// The starting pose (x values per row y) and its round of steps.
#[derive(Default)]
struct Frames {
    rows: Vec<Vec<i16>>,
    transitions: Vec<Transition>,
}

/// `frames.data`, parsed on first use.
fn frames() -> &'static Frames {
    static FRAMES_PARSED: OnceLock<Frames> = OnceLock::new();
    FRAMES_PARSED.get_or_init(|| parse(FRAMES))
}

/// A `# Name` header, then x per row (blank = empty row), then `remove | add # label` steps (lone `|` = a rest).
fn parse(data: &str) -> Frames {
    let mut frames = Frames::default();
    for line in data.lines() {
        if line.starts_with('#') {
            continue;
        }
        match line.split_once('|') {
            Some((remove, add)) => frames.transitions.push(Transition {
                remove: dots(remove),
                add: dots(add.split_once('#').map_or(add, |(add, _label)| add)),
            }),
            None => frames
                .rows
                .push(line.split_whitespace().map(number).collect()),
        }
    }
    frames
}

fn dots(list: &str) -> Vec<(i16, i16)> {
    let dot = |d: &str| d.split_once(',').map(|(x, y)| (number(x), number(y)));
    list.split_whitespace()
        .map(|d| dot(d).expect("x,y dot"))
        .collect()
}

fn number(text: &str) -> i16 {
    text.parse().expect("frames.data number")
}
