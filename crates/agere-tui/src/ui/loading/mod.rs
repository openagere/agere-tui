//! Loading area: a spinner, gradient status label, and key hints.

pub mod easter_eggs;
pub mod failure;
mod hint;
mod line;
mod wrap;

pub(crate) use hint::queue as queue_hints;

use std::time::Duration;

use crate::clock::UiInstant;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::rng::Rng;
use super::theme;
use crate::app::App;

/// Default label; `reasoning` entries swap it for `THINKING_LOADING_STATUS`.
pub const DEFAULT_LOADING_STATUS: &str = "Generating";
pub const THINKING_LOADING_STATUS: &str = "Thinking";
pub const INITIALIZING_LOADING_STATUS: &str = "Initializing";
/// Label while a turn retries after a transient failure.
pub const RETRYING_LOADING_STATUS: &str = "Retrying";
/// Label for a slash command fetching in the background (`/whoami`).
pub const COMMAND_LOADING_STATUS: &str = "Loading";
/// The loader of a session the Sessions page is opening.
pub const OPENING_SESSION_STATUS: &str = "Opening session";
/// The loader of a `/clear` the server is still settling.
pub const CLEARING_STATUS: &str = "Starting a new conversation";
pub const RELOADING_STATUS: &str = "Reloading";
pub const SHELL_LOADING_STATUS: &str = "Running command";

/// Spinner glyph + label gradient state, recreated at the start of each turn.
pub struct LoadingAnim {
    frame: usize,
    /// Current label text (`Generating`/`Thinking`), mirroring `_base_status`.
    label: String,
    /// An easter egg shown in place of `label`, rolled whenever `label` changes.
    egg: Option<&'static str>,
    eggs: easter_eggs::Mode,
    rng: Rng,
    /// Blocking callback label, mirroring `_action_required_status`.
    action_required: Option<String>,
    /// Label to restore once the callback is answered.
    label_before_action_required: Option<String>,
    /// Elapsed time already accumulated before the current pause.
    paused_total: Duration,
    /// When the elapsed counter was paused, or `None` while it runs.
    pause_start: Option<UiInstant>,
}

impl Default for LoadingAnim {
    fn default() -> Self {
        let mut anim = Self {
            frame: 0,
            label: String::new(),
            egg: None,
            eggs: easter_eggs::mode(),
            rng: Rng::default(),
            action_required: None,
            label_before_action_required: None,
            paused_total: Duration::default(),
            pause_start: None,
        };
        anim.assign(DEFAULT_LOADING_STATUS);
        anim
    }
}

impl LoadingAnim {
    /// Current label text (`Generating`/`Thinking`/`Retrying`), never an easter egg.
    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn shown(&self) -> &str {
        self.egg.unwrap_or(&self.label)
    }

    /// Change the label, rolling a new egg; setting the same label keeps the current text.
    fn assign(&mut self, label: &str) {
        if self.label == label {
            return;
        }
        self.label = label.to_owned();
        self.egg = easter_eggs::hatch(self.eggs, &mut self.rng, label);
    }

    /// Set the label without disturbing the spinner or gradient.
    pub fn set_label(&mut self, label: &str) {
        if let Some(action_required) = &self.action_required {
            if action_required != label {
                self.label_before_action_required = Some(label.to_owned());
            }
            return;
        }
        self.assign(label);
    }

    /// The blocking user-action label, while one shows.
    pub fn action_required(&self) -> Option<&str> {
        self.action_required.as_deref()
    }

    /// Show a blocking user-action label and freeze the elapsed counter.
    pub fn begin_action_required(&mut self, label: &str) {
        if self.action_required.is_none() {
            self.label_before_action_required = Some(self.label.clone());
            self.pause_start = Some(crate::clock::now());
        }
        self.action_required = Some(label.to_owned());
        self.assign(label);
    }

    /// Resume progress once the callback has been answered.
    pub fn end_action_required(&mut self) {
        if self.action_required.take().is_none() {
            return;
        }
        if let Some(pause_start) = self.pause_start.take() {
            self.paused_total += crate::clock::since(pause_start);
        }
        let label = self
            .label_before_action_required
            .take()
            .unwrap_or_else(|| DEFAULT_LOADING_STATUS.to_owned());
        self.assign(&label);
    }

    /// Turn elapsed time, excluding whatever a blocking callback froze.
    fn elapsed(&self, since: UiInstant) -> Duration {
        let running = match self.pause_start {
            Some(pause_start) => pause_start.duration_since(since),
            None => crate::clock::since(since),
        };
        running.saturating_sub(self.paused_total)
    }

    pub fn tick(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    pub fn spans(&self, label: &str, width: u16) -> Vec<Span<'static>> {
        let label = label
            .trim_end()
            .trim_end_matches('…')
            .trim_end_matches("...")
            .trim_end();
        let width = usize::from(width);
        let bars = width.saturating_sub(label.width() + 6).clamp(1, 5);
        let mut room = width.saturating_sub(6 + bars);
        let mut visible = "";
        for (i, g) in label.grapheme_indices(true) {
            let Some(left) = room.checked_sub(g.width()) else {
                break;
            };
            room = left;
            visible = &label[..i + g.len()];
        }
        let visible = visible.trim_end_matches(['.', '…', ' ']);
        // Advance 130 ms along the original curve per 100 ms UI tick.
        const CYCLE_MS: usize = 5000;
        let elapsed = self.frame.wrapping_mul(130) % CYCLE_MS;
        let phase = (elapsed.min(CYCLE_MS - elapsed) as f32 - 400.0) / 70.0;
        let mut spans = Vec::with_capacity(visible.len() + 11);
        const BEATS: [(usize, f32); 5] = [(7, 0.05), (9, 0.55), (6, 0.21), (8, 0.86), (7, 0.45)];
        for (i, &(rate, offset)) in BEATS.iter().take(bars).enumerate() {
            let beat = ((self.frame % 77 * rate) as f32 / 77.0 + offset).fract();
            let energy = 0.24 + 0.76 * crest(beat, 0.28, 0.28) + 0.38 * crest(beat, 0.70, 0.24);
            let peak = 10.0 * i as f32 / (bars - 1).max(1) as f32;
            let glow = crest(phase, peak, 5.2);
            let height = glow + (1.0 - glow) * 0.55 * energy;
            let brightness = glow + (1.0 - glow) * (0.30 + 0.30 * energy);
            let bar = LEVELS[(height * 3.0).round() as usize];
            spans.push(Span::styled(bar, light(brightness)));
        }
        spans.push(Span::raw(" "));
        let length = visible.width().saturating_sub(1).max(1) as f32;
        let mut x = 0;
        for g in visible.graphemes(true) {
            let columns = g.width();
            let center = x as f32 + columns.saturating_sub(1) as f32 / 2.0;
            let glow = crest(phase, 12.0 + 12.0 * center / length, 4.2);
            spans.push(Span::styled(g.to_owned(), light(0.55 + 0.45 * glow)));
            x += columns;
        }
        spans.push(Span::raw(" "));
        for peak in [26.0, 28.0, 30.0] {
            let height = crest(phase, peak, 5.0);
            let dot = ["⠄", "⠂", "⠁"][(height * 2.0).round() as usize];
            spans.push(Span::styled(dot, light(0.33 + 0.67 * height)));
        }
        spans.push(Span::raw(" "));
        spans
    }
}

const LEVELS: [&str; 4] = ["\u{2800}", "⡀", "⡄", "⡆"];

/// Use spare columns only, after wrapping and status chip layout.
pub(super) fn inset(line: &Line, width: u16) -> u16 {
    if line
        .spans
        .first()
        .is_some_and(|s| LEVELS.contains(&s.content.as_ref()))
    {
        usize::from(width).saturating_sub(line.width()).min(2) as u16
    } else {
        0
    }
}

fn crest(phase: f32, peak: f32, radius: f32) -> f32 {
    let distance = (phase - peak).abs() / radius;
    if distance >= 1.0 {
        return 0.0;
    }
    0.5 + 0.5 * (distance * std::f32::consts::PI).cos()
}

fn light(level: f32) -> Style {
    if theme::is_ansi() || !theme::color_system::truecolor() {
        return if level >= 0.75 {
            theme::text(theme::foreground())
        } else {
            theme::muted_style()
        };
    }
    theme::text(theme::blend(
        theme::background(),
        theme::auto_contrast(),
        level,
    ))
}

pub fn draw(app: &App, f: &mut Frame, area: Rect) {
    // A viewed child shows its own status, never the main session's startup failure.
    if area.height == 0 || (app.subagents.viewed_child().is_none() && failure::draw(app, f, area)) {
        return;
    }
    let Some(spans) = line::spans(app, area.width) else {
        return;
    };
    let rows = wrap::rows(spans, area.width);
    let height = (rows.len() as u16).min(area.height);
    let top = area.bottom() - height;
    for (y, row) in (top..).zip(rows).take(usize::from(height)) {
        let pad = inset(&row, area.width);
        f.render_widget(row, Rect::new(area.x + pad, y, area.width - pad, 1));
    }
}

/// The rows the loading line takes at `width`, its hints wrapped instead of cut.
pub fn rows(app: &App, width: u16) -> u16 {
    line::spans(app, width).map_or(1, |spans| wrap::rows(spans, width).len().max(1) as u16)
}

/// Columns the loading line takes unwrapped, so the rail beside it never clips it.
pub fn width(app: &App) -> u16 {
    spans_width(&line::measured(app, None).unwrap_or_default())
}

/// The columns a waiting line shrinks to (`Waiting`); `None` for a line that does not shrink.
pub fn narrow_width(app: &App) -> Option<u16> {
    let narrow = spans_width(&line::measured(app, Some(0)).unwrap_or_default());
    (narrow < width(app)).then_some(narrow)
}

/// Columns `spans` take on one row.
fn spans_width(spans: &[Span]) -> u16 {
    let width: usize = spans.iter().map(Span::width).sum();
    u16::try_from(width).unwrap_or(u16::MAX)
}

/// Columns of the loading line's widest part that cannot wrap or shrink, so a narrow column never clips its label.
pub fn min_width(app: &App) -> u16 {
    let spans = line::measured(app, Some(0)).unwrap_or_default();
    let widest = wrap::rows(spans, 0)
        .iter()
        .map(Line::width)
        .max()
        .unwrap_or(0);
    u16::try_from(widest).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests;
