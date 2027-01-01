//! Footer context gauge and session input counts.

use crate::utils::text::format_compact_count;

use super::footer_fit::{Form, Tone};

/// Cells of a wide gauge; each holds eight steps.
pub const BAR_CELLS: usize = 6;
const EIGHTHS: [&str; 8] = ["▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"];
const LEVELS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
/// The monthly Agere Code allowance from `account/read`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usage {
    pub percent: f64,
    /// Usage past 100% is billed instead of paused.
    pub payg: bool,
}

/// A fill on a track `cells` wide, eighth-cell precise; any use lights a step and only 100% fills it.
pub fn bar(percent: f64, cells: usize) -> (String, Tone) {
    (
        fill(percent, cells * 8, |step| bar_cells(step, cells)),
        Tone::Gauge,
    )
}

/// One cell rising from the bottom; empty only at 0%.
pub fn level(percent: f64) -> (String, Tone) {
    let text = fill(percent, 8, |step| match step {
        0 => " ".to_owned(),
        step => LEVELS[step - 1].to_owned(),
    });
    (text, Tone::Gauge)
}

/// `render` the step out of `steps`, rounded but never full before 100% nor empty above 0%.
fn fill(percent: f64, steps: usize, render: impl Fn(usize) -> String) -> String {
    let percent = percent.clamp(0.0, 100.0);
    let step = (percent / 100.0 * steps as f64).round() as usize;
    let step = match percent {
        _ if steps == 0 => 0,
        p if p >= 100.0 => steps,
        p if p > 0.0 => step.clamp(1, steps.saturating_sub(1).max(1)),
        _ => 0,
    };
    render(step)
}

fn bar_cells(steps: usize, cells: usize) -> String {
    let (full, part) = (steps / 8, steps % 8);
    let mut text = EIGHTHS[7].repeat(full);
    if part > 0 {
        text.push_str(EIGHTHS[part - 1]);
    }
    let pad = cells.saturating_sub(text.chars().count());
    text.push_str(&" ".repeat(pad));
    text
}

fn percent_label(percent: f64) -> String {
    format!("{}%", percent.max(0.0).round() as u64)
}

/// `ctx ▍      23k/600k`, `ctx ▁ 4%`, then `ctx ▁`; `ctx –/600k` then `ctx –`
/// twice while `unmeasured`, one form per narrowing step; absent while `max == 0`.
pub fn context_forms((current, max): (u64, u64), unmeasured: bool) -> Vec<Form> {
    if max == 0 {
        return vec![];
    }
    if unmeasured {
        let label = || ("ctx ".to_owned(), Tone::Muted);
        let max = format_compact_count(max);
        return vec![
            vec![label(), (format!("–/{max}"), Tone::Muted)],
            vec![label(), ("–".to_owned(), Tone::Muted)],
            vec![label(), ("–".to_owned(), Tone::Muted)],
        ];
    }
    let percent = (current as f64 / max as f64 * 100.0).min(100.0);
    let counts = format!(
        "{}/{}",
        format_compact_count(current),
        format_compact_count(max)
    );
    let label = || ("ctx ".to_owned(), Tone::Muted);
    let tail = |text: String| (format!(" {text}"), Tone::Muted);
    vec![
        vec![label(), bar(percent, BAR_CELLS), tail(counts)],
        vec![label(), level(percent), tail(percent_label(percent))],
        vec![label(), level(percent)],
    ]
}

pub(super) fn token_count(value: u64) -> String {
    let mut count = format_compact_count(value);
    count.make_ascii_uppercase();
    count
}

pub(super) fn cache_rate(prompt: u64, cached: u64) -> Option<f64> {
    (prompt > 0).then(|| cached.min(prompt) as f64 * 100.0 / prompt as f64)
}

pub fn usage_forms((prompt, cached): (u64, u64)) -> Vec<Form> {
    let Some(rate) = cache_rate(prompt, cached) else {
        return vec![];
    };
    let short = vec![
        ("used ".to_owned(), Tone::Muted),
        (token_count(prompt), Tone::Muted),
    ];
    let mut full = short.clone();
    full.push((format!(" {rate:.0}%"), Tone::Error));
    vec![full, short]
}
