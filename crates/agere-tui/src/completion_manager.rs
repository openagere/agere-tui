//! Shared slash-command, file-path, plugin and skill-mention completion state.

use crate::app::App;
use crate::commands;
use crate::dir_completion;
use crate::input_modes::InputMode;
use crate::skill::SkillOrigin;
use crate::utils::fuzzy;

mod file_entries;
pub mod plugin_entries;
mod skill_entries;

#[derive(Clone, PartialEq)]
pub struct CompletionEntry {
    pub label: String,
    pub description: String,
    /// Where a skill or plugin row comes from; `None` for built-in commands and files.
    pub origin: Option<Origin>,
}

/// The tag leading a row's description: a skill's origin, or `plugin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Skill(SkillOrigin),
    Plugin,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Self::Skill(origin) => origin.label(),
            Self::Plugin => "plugin",
        }
    }
}

enum ActiveCompletion {
    Slash,
    PluginSubcommand {
        command_idx: usize,
        start: usize,
        end: usize,
    },
    File {
        start: usize,
        end: usize,
    },
    Skill {
        start: usize,
        end: usize,
    },
    Dir {
        start: usize,
        end: usize,
    },
}

pub fn input_changed(app: &mut App) {
    crate::vim::exit_visual(app);
    app.completion.dirs.retry_failed();
    app.completion.dismissed = false;
    app.completion.selected = 0;
    app.completion.scroll = 0;
    app.completion.reveal = false;
    app.completion.picked = false;
    refresh(app);
}

/// Close the popup after history recall: a recalled slash/`@` entry must not reopen the menu, so the next Up/Down keeps recalling; it reopens on the next real edit.
pub fn reset_for_recall(app: &mut App) {
    app.completion.dismissed = true;
    app.completion.entries.clear();
    app.completion.selected = 0;
    app.completion.scroll = 0;
    app.completion.reveal = false;
    app.completion.picked = false;
}

pub fn refresh(app: &mut App) {
    app.chat_input.sync_mentions();
    // The /btw box takes plain questions: no command or file menu.
    if app.completion.dismissed || app.side_question.typing || !crate::vim::allows_completion(app) {
        app.completion.entries.clear();
        return;
    }
    let active = active(app);
    // A folder list read for an earlier `/cd` is read again the next time:
    // a folder created meanwhile shows.
    if !matches!(active, Some(ActiveCompletion::Dir { .. })) {
        dir_completion::forget(app);
    }
    if !matches!(active, Some(ActiveCompletion::File { .. })) {
        app.completion.dirs.forget();
    }
    let entries = match active {
        Some(ActiveCompletion::Slash) => slash_entries(app),
        Some(ActiveCompletion::PluginSubcommand {
            command_idx,
            start,
            end,
        }) => plugin_subcommand_entries(app, command_idx, start, end),
        Some(ActiveCompletion::File { start, end }) => {
            app.completion.plugins.wanted = true;
            let mut entries = plugin_entries::entries(app, start, end);
            if app.session.startup_config.enable_file_autocomplete {
                entries.extend(file_entries::entries(app, start, end));
            }
            entries
        }
        Some(ActiveCompletion::Skill { start, end }) => skill_entries::entries(app, start, end),
        Some(ActiveCompletion::Dir { start, end }) => dir_completion::entries(app, start, end),
        None => Vec::new(),
    };
    // The highlighted item survives only re-renders that leave the
    // list identical; a caret move that
    // lands on another token rebuilds a different list and restarts at the top.
    if entries != app.completion.entries {
        app.completion.selected = 0;
        app.completion.scroll = 0;
        app.completion.reveal = false;
        app.completion.picked = false;
    }
    app.completion.entries = entries;
}

/// Apply a file-index update not yet seen, so a frame never pairs a ready
/// index with a stale `@` popup. Returns whether one landed.
pub fn sync_files(app: &mut App) -> bool {
    if app.completion.files.take_update() {
        refresh(app);
        return true;
    }
    false
}

pub fn is_open(app: &App) -> bool {
    !app.completion.entries.is_empty()
}

pub fn navigate(app: &mut App, down: bool) {
    let count = app.completion.entries.len();
    if count == 0 {
        return;
    }
    app.completion.selected = if down {
        (app.completion.selected + 1) % count
    } else {
        (app.completion.selected + count - 1) % count
    };
    app.completion.reveal = true;
    app.completion.picked = true;
}

pub fn wheel(app: &mut App, down: bool, delta: usize) {
    app.completion.scroll = if down {
        app.completion.scroll.saturating_add(delta)
    } else {
        app.completion.scroll.saturating_sub(delta)
    };
}

pub fn dismiss(app: &mut App) -> bool {
    if !is_open(app) {
        return false;
    }
    app.completion.dismissed = true;
    app.completion.entries.clear();
    app.completion.dirs.forget();
    true
}

pub fn accept(app: &mut App) -> bool {
    accept_with(app, false)
}

/// Accept the highlighted entry; with `descend`, a folder keeps the popup open on its entries.
fn accept_with(app: &mut App, descend: bool) -> bool {
    let Some(entry) = app.completion.entries.get(app.completion.selected) else {
        return false;
    };
    let mut replacement = entry.label.clone();
    let plugin = entry.origin == Some(Origin::Plugin);
    app.chat_input.sync_mentions();
    match active(app) {
        Some(ActiveCompletion::Slash) => {
            app.chat_input.input = replacement
                .strip_prefix('/')
                .unwrap_or(&replacement)
                .to_owned();
            app.chat_input.cursor = app.chat_input.input.len();
        }
        Some(ActiveCompletion::PluginSubcommand {
            command_idx,
            start,
            end,
        }) => {
            let sub = app
                .completion
                .plugin_commands
                .get(command_idx)
                .and_then(|cmd| cmd.subcommands.iter().find(|sub| sub.name == replacement));
            let hint = sub.and_then(|s| s.input_hint.as_deref()).unwrap_or("");
            let has_hint = !hint.is_empty();
            let requires_arg = hint.starts_with('<');
            let append_space = (descend && has_hint) || requires_arg;
            app.chat_input.input.replace_range(start..end, &replacement);
            if append_space {
                app.chat_input.input.insert(start + replacement.len(), ' ');
            }
            app.chat_input.cursor = start + replacement.len() + usize::from(append_space);
        }
        Some(ActiveCompletion::File { start, end }) if plugin => {
            plugin_entries::insert(app, &replacement, start, end)
        }
        Some(ActiveCompletion::File { start, end }) => {
            if file_entries::insert(app, &replacement, start, end, descend) {
                return true;
            }
        }
        Some(ActiveCompletion::Skill { start, end }) => {
            let mention_end = start + replacement.len();
            replacement.push(' ');
            app.chat_input.input.replace_range(start..end, &replacement);
            app.chat_input.cursor = start + replacement.len();
            app.chat_input.sync_mentions_at(start);
            app.chat_input.add_mention(start, mention_end);
        }
        Some(ActiveCompletion::Dir { start, end }) => {
            dir_completion::insert(app, start, end, &replacement);
            if descend {
                app.chat_input.anchor = None;
                input_changed(app);
                return true;
            }
        }
        None => return false,
    }
    app.chat_input.anchor = None;
    app.completion.dismissed = true;
    app.completion.entries.clear();
    app.completion.selected = 0;
    app.completion.scroll = 0;
    app.completion.picked = false;
    true
}

/// Enter's accept: a typed built-in runs as typed, even one completion hides
/// (`/pr` with its feature off). A `/cd` path that names a folder runs as typed
/// too, unless the arrows picked one: otherwise Enter moves into the folder
/// highlighted.
pub fn accept_on_enter(app: &mut App) -> bool {
    let typed = match active(app) {
        Some(ActiveCompletion::Slash) => {
            commands::parse(&format!("/{}", app.chat_input.input)).is_some()
        }
        Some(ActiveCompletion::PluginSubcommand {
            command_idx,
            start,
            end,
        }) => {
            let exact = app
                .completion
                .plugin_commands
                .get(command_idx)
                .is_some_and(|cmd| {
                    cmd.subcommands
                        .iter()
                        .any(|sub| sub.name == app.chat_input.input[start..end])
                });
            !app.completion.picked && (start == end || exact)
        }
        Some(ActiveCompletion::Dir { start, end }) => {
            !app.completion.picked && dir_completion::names_a_folder(app, start, end)
        }
        // A shell argument like `@types/node` runs as typed unless the arrows picked or it names the highlighted path.
        Some(ActiveCompletion::File { start, end }) => {
            app.chat_input.mode == InputMode::Bash
                && !app.completion.picked
                && !file_entries::names_selected(app, start, end)
        }
        _ => false,
    };
    !typed && accept(app)
}

/// Tab accepts like `accept`, but descends into a folder, and leaves a space after a slash command so its arguments (and hint) follow.
pub fn tab(app: &mut App) {
    let slash = matches!(active(app), Some(ActiveCompletion::Slash));
    if accept_with(app, true) && slash {
        app.chat_input.input.push(' ');
        app.chat_input.cursor = app.chat_input.input.len();
        if app.completion.plugin_commands.iter().any(|cmd| {
            !cmd.subcommands.is_empty()
                && app.chat_input.input.strip_suffix(' ') == Some(cmd.name.as_str())
        }) {
            input_changed(app);
        }
    }
}

/// True when an `@` token is open: it completes files and plugins.
pub fn active_is_at_mention(app: &App) -> bool {
    matches!(active(app), Some(ActiveCompletion::File { .. }))
}

/// True when Enter should accept the highlighted completion without submitting.
pub fn active_accepts_without_submit(app: &App) -> bool {
    if active_is_mention_kind(app) {
        return true;
    }
    let Some(ActiveCompletion::PluginSubcommand {
        command_idx,
        start,
        end,
    }) = active(app)
    else {
        return false;
    };
    if start == end && !app.completion.picked {
        return false;
    }
    let Some(entry) = app.completion.entries.get(app.completion.selected) else {
        return false;
    };
    app.completion
        .plugin_commands
        .get(command_idx)
        .and_then(|cmd| cmd.subcommands.iter().find(|sub| sub.name == entry.label))
        .and_then(|sub| sub.input_hint.as_deref())
        .is_some_and(|hint| hint.starts_with('<'))
}

fn active_is_mention_kind(app: &App) -> bool {
    match active(app) {
        Some(ActiveCompletion::File { .. }) => app.chat_input.mode != InputMode::Bash,
        Some(ActiveCompletion::Skill { .. }) => true,
        _ => false,
    }
}

/// True when the active completion is an inline `@file` or `/skill` mention,
/// which accepts on Enter without submitting, unlike a slash completion which
/// runs the command. A shell command has no `@file` mentions.
pub fn active_is_mention(app: &App) -> bool {
    active_is_mention_kind(app)
}

fn active(app: &App) -> Option<ActiveCompletion> {
    let input = &app.chat_input.input;
    let caret = crate::chat_input::clamp_offset(input, app.chat_input.cursor);
    // An accepted mention is settled: the caret after it completes nothing.
    if app
        .chat_input
        .mentions
        .spans(input)
        .iter()
        .any(|mention| mention.end == caret)
    {
        return None;
    }
    if let Some((start, end)) = dir_completion::span(app, caret) {
        return Some(ActiveCompletion::Dir { start, end });
    }
    if let Some(start) = skill_entries::mention_start(app) {
        return Some(ActiveCompletion::Skill { start, end: caret });
    }
    if app.chat_input.mode == InputMode::Slash {
        let Some(first_ws) = input.find(char::is_whitespace) else {
            return Some(ActiveCompletion::Slash);
        };
        let cmd_name = &input[..first_ws];
        let rest = &input[first_ws..];
        let ws_len = rest
            .char_indices()
            .find(|(_, ch)| !ch.is_whitespace())
            .map_or(rest.len(), |(idx, _)| idx);
        let token_start = first_ws + ws_len;
        if caret < token_start || input[token_start..].contains(char::is_whitespace) {
            return None;
        }
        let command_idx = app
            .completion
            .plugin_commands
            .iter()
            .position(|cmd| cmd.name == cmd_name && !cmd.subcommands.is_empty())?;
        return Some(ActiveCompletion::PluginSubcommand {
            command_idx,
            start: token_start,
            end: input.len(),
        });
    }
    let start = file_entries::mention_start(&input[..caret])?;
    file_entries::is_open(&input[start + 1..caret])
        .then_some(ActiveCompletion::File { start, end: caret })
}

/// `/help` and `/config` outrank equal matches, on the `fuzzy::score` scale.
fn boost(label: &str) -> i64 {
    match label {
        "/help" => 40,
        "/config" => 20,
        _ => 0,
    }
}

/// Replace the session's offered commands on initial attach and every runtime update.
pub(crate) fn refresh_commands(app: &mut App, response: &serde_json::Value) {
    let mut labels: std::collections::HashSet<_> =
        commands::entries(&app.completion.skills, |feature| feature.is_on(app))
            .into_iter()
            .map(|entry| entry.label)
            .collect();
    app.completion.plugin_commands = crate::server::RuntimeSnapshot::read(response)
        .unwrap_or_default()
        .plugin_commands
        .into_iter()
        .filter(|cmd| {
            !cmd.name.is_empty()
                && !cmd.name.contains(char::is_whitespace)
                && !cmd.command_id.is_empty()
                && !cmd.revision.is_empty()
                && labels.insert(format!("/{}", cmd.name))
        })
        .take(256)
        .map(|mut cmd| {
            let mut seen = std::collections::HashSet::new();
            cmd.subcommands = cmd
                .subcommands
                .into_iter()
                .filter(|sub| {
                    !sub.name.is_empty()
                        && !sub.name.contains(char::is_whitespace)
                        && seen.insert(sub.name.clone())
                })
                .take(64)
                .collect();
            cmd
        })
        .collect();
}

/// Inline argument hint for plugin commands and their subcommands after a trailing space.
pub fn plugin_argument_hint<'a>(app: &'a App, prefix: Option<char>, body: &str) -> Option<&'a str> {
    let trimmed = body.strip_suffix(' ').filter(|_| prefix == Some('/'))?;
    if trimmed.ends_with(char::is_whitespace) {
        return None;
    }
    let mut parts = trimmed.split_whitespace();
    let cmd_name = parts.next()?;
    let cmd = app
        .completion
        .plugin_commands
        .iter()
        .find(|cmd| cmd.name == cmd_name)?;
    match (parts.next(), parts.next()) {
        (None, None) if cmd.subcommands.is_empty() => {
            cmd.input_hint.as_deref().filter(|hint| !hint.is_empty())
        }
        (Some(sub_name), None) => cmd
            .subcommands
            .iter()
            .find(|sub| sub.name == sub_name)
            .and_then(|sub| sub.input_hint.as_deref())
            .filter(|hint| !hint.is_empty()),
        _ => None,
    }
}

fn plugin_subcommand_entries(
    app: &App,
    command_idx: usize,
    start: usize,
    end: usize,
) -> Vec<CompletionEntry> {
    let Some(cmd) = app.completion.plugin_commands.get(command_idx) else {
        return Vec::new();
    };
    let input = &app.chat_input.input;
    let caret = crate::chat_input::clamp_offset(input, app.chat_input.cursor).min(end);
    let query = input[start..caret].to_lowercase();
    let to_entry = |sub: &crate::server::CommandSubcommandView| CompletionEntry {
        label: sub.name.clone(),
        description: match &sub.input_hint {
            Some(hint) if !hint.is_empty() => format!("{} · {hint}", sub.description),
            _ => sub.description.clone(),
        },
        origin: Some(Origin::Plugin),
    };
    if query.is_empty() {
        return cmd.subcommands.iter().map(to_entry).collect();
    }
    let mut scored: Vec<(i64, CompletionEntry)> = cmd
        .subcommands
        .iter()
        .filter_map(|sub| {
            let score = fuzzy::score(&query, &sub.name.to_lowercase())?;
            Some((score, to_entry(sub)))
        })
        .collect();
    scored.sort_by(|(a, left), (b, right)| b.cmp(a).then_with(|| left.label.cmp(&right.label)));
    scored.into_iter().map(|(_, entry)| entry).collect()
}

pub(crate) fn command_ref(app: &App, text: &str) -> Option<crate::server::CommandRef> {
    let name = text.split_whitespace().next()?.strip_prefix('/')?;
    let cmd = app
        .completion
        .plugin_commands
        .iter()
        .find(|cmd| cmd.name == name)?;
    Some(crate::server::CommandRef {
        command_id: cmd.command_id.clone(),
        revision: cmd.revision.clone(),
    })
}

/// Best match first, breaking ties alphabetically.
fn slash_entries(app: &App) -> Vec<CompletionEntry> {
    // Complete on the text up to the caret, or the whole text at the very start.
    let input = &app.chat_input.input;
    let end = crate::chat_input::clamp_offset(input, app.chat_input.cursor);
    let query = if end == 0 {
        input.as_str()
    } else {
        &input[..end]
    }
    .to_lowercase();
    let mut entries = commands::entries(&app.completion.skills, |feature| feature.is_on(app));
    entries.extend(
        app.completion
            .plugin_commands
            .iter()
            .map(|cmd| CompletionEntry {
                label: format!("/{}", cmd.name),
                description: if !cmd.subcommands.is_empty() {
                    cmd.description.clone()
                } else {
                    match &cmd.input_hint {
                        Some(hint) => format!("{} · {hint}", cmd.description),
                        None => cmd.description.clone(),
                    }
                },
                origin: Some(Origin::Plugin),
            }),
    );
    let mut scored: Vec<(i64, CompletionEntry)> = entries
        .into_iter()
        .filter_map(|entry| {
            let score =
                fuzzy::score(&query, &entry.label[1..].to_lowercase())? + boost(&entry.label);
            Some((score, entry))
        })
        .collect();
    scored.sort_by(|(a, left), (b, right)| b.cmp(a).then_with(|| left.label.cmp(&right.label)));
    scored.into_iter().map(|(_, entry)| entry).collect()
}
