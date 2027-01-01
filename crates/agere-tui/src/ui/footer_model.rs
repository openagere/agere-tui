//! The bottom bar's model and mode labels, right of the cwd: the model with its thinking level, then the agent and approval policy. `forms` lists each width the bar may paint, widest first.

use ratatui::style::Color;
use ratatui::text::Span;

use super::theme;
use crate::agents;
use crate::app::App;
use crate::rail::nav::Chrome;
use crate::server::AgentSafety;
use crate::utils::text::ellipsize;

/// Between the model and the mode label, and between the agent and the policy.
const SEP: &str = " · ";
/// The model's name shrinks to this many cells before it hides.
const MODEL_FLOOR: usize = 12;

/// Cells of one part, counted from the segment's first cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cells {
    pub offset: u16,
    pub width: u16,
}

/// One painted form of the labels; the default form is empty and hidden.
#[derive(Clone, Debug, Default)]
pub struct Segment {
    pub spans: Vec<Span<'static>>,
    pub width: usize,
    /// The model's letter, name and thinking level.
    pub model: Cells,
    /// The thinking level's letter and text, at the end of `model`.
    pub thinking: Cells,
    /// The policy's letter and name; an agent prefix before it opens nothing.
    pub mode: Cells,
}

/// The mode label's parts, known before any form is laid out.
struct Mode {
    agent: String,
    policy: String,
    color: Color,
    letter: Option<Span<'static>>,
}

/// The painted forms, widest first: the model with its thinking level, the model alone, the model elided, the mode alone, then nothing.
pub fn forms(app: &App) -> Vec<Segment> {
    let mode = mode_parts(app);
    let model = app.session.startup_config.active_model.as_str();
    let (name, thinking) = model.find('[').map_or((model, ""), |at| model.split_at(at));
    let named = [
        (name.to_owned(), thinking),
        (name.to_owned(), ""),
        (ellipsize(name, MODEL_FLOOR), ""),
    ];
    let mut forms: Vec<Segment> = named
        .iter()
        .filter(|(name, _)| !name.is_empty())
        .map(|(name, thinking)| build(app, Some((name.as_str(), *thinking)), mode.as_ref()))
        .collect();
    if mode.is_some() {
        forms.push(build(app, None, mode.as_ref()));
    }
    forms.push(Segment::default());
    forms
}

fn mode_parts(app: &App) -> Option<Mode> {
    let policy = agents::displayed(app);
    let bypass = agents::bypass_tool_permissions(app);
    let policy_name = agents::indicator_policy_name(policy, bypass).to_string();
    let agent = agents::indicator_agent_name(app)
        .map(|agent| format!("{agent}{SEP}"))
        .unwrap_or_default();
    if policy_name.is_empty() && agent.is_empty() {
        return None;
    }
    let color = safety_color(agents::indicator_safety(policy, bypass));
    let letter = super::rail::chrome_letter(app, Chrome::Mode).filter(|_| !policy_name.is_empty());
    Some(Mode {
        agent,
        policy: policy_name,
        color,
        letter,
    })
}

/// The policy label's color per safety; the bottom bar's text stays neutral.
fn safety_color(safety: AgentSafety) -> Color {
    match safety {
        AgentSafety::Safe => theme::success(),
        AgentSafety::Neutral => theme::muted(),
        AgentSafety::Destructive | AgentSafety::Smart => theme::warning(),
        AgentSafety::Yolo => theme::error(),
    }
}

/// Lay one form out: the model with its thinking level, the separator, then the mode label.
fn build(app: &App, model: Option<(&str, &str)>, mode: Option<&Mode>) -> Segment {
    let mut out = Builder::default();
    let mut seg = Segment::default();
    if let Some((name, thinking)) = model {
        let start = out.at();
        if let Some(letter) = super::rail::chrome_letter(app, Chrome::Model) {
            out.push(letter);
        }
        out.push(Span::styled(
            name.to_owned(),
            theme::text(theme::foreground()),
        ));
        if !thinking.is_empty() {
            let letter = super::rail::chrome_letter(app, Chrome::Thinking);
            // A space parts the thinking level's letter from the model name.
            if letter.is_some() {
                out.push(Span::raw(" "));
            }
            let thinking_start = out.at();
            if let Some(letter) = letter {
                out.push(letter);
            }
            out.push(Span::styled(thinking.to_owned(), theme::muted_style()));
            seg.thinking = Cells {
                offset: thinking_start,
                width: out.at() - thinking_start,
            };
        }
        seg.model = Cells {
            offset: start,
            width: out.at() - start,
        };
    }
    if let (Some(_), Some(_)) = (model, mode) {
        out.push(Span::styled(SEP, theme::muted_style()));
    }
    if let Some(mode) = mode {
        if !mode.agent.is_empty() {
            out.push(Span::styled(mode.agent.clone(), theme::text(mode.color)));
        }
        let start = out.at();
        if let Some(letter) = mode.letter.clone() {
            out.push(letter);
        }
        out.push(Span::styled(mode.policy.clone(), theme::text(mode.color)));
        seg.mode = Cells {
            offset: start,
            width: out.at() - start,
        };
    }
    seg.width = out.width;
    seg.spans = out.spans;
    seg
}

/// The spans and their total width, built left to right.
#[derive(Default)]
struct Builder {
    spans: Vec<Span<'static>>,
    width: usize,
}

impl Builder {
    fn push(&mut self, span: Span<'static>) {
        self.width += span.width();
        self.spans.push(span);
    }

    fn at(&self) -> u16 {
        self.width as u16
    }
}
