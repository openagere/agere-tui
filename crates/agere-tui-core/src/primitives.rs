//! Pure state models for ATP declarative UI primitives (`Command`, `Catalog`, `Form`, `Panel`, `Notice`).

use std::collections::{BTreeMap, VecDeque};

use agere_protocol::{
    Capabilities, CatalogDescriptor, CatalogItem, CommandDescriptor, FormSchema, NoticePayload,
    PanelSlot, PanelUpdate,
};
use serde_json::Value;

const MAX_PANELS: usize = 32;
const MAX_NOTICES: usize = 16;

/// Combined built-in and server-advertised slash command registry.
#[derive(Clone, Debug, Default)]
pub struct CommandRegistry {
    builtins: Vec<CommandDescriptor>,
    server: Vec<CommandDescriptor>,
}

impl CommandRegistry {
    pub fn with_builtins() -> Self {
        let builtins = [
            ("/help", "Show available commands"),
            ("/theme", "Select color theme"),
            ("/vim", "Toggle Vim editing mode"),
            ("/copy", "Copy latest message or selection"),
            ("/keybindings", "Show keyboard shortcuts"),
            ("/debug", "Open diagnostic logs"),
            ("/quit", "Exit the TUI"),
            ("/clear", "Clear current conversation"),
            ("/resume", "Resume a saved session"),
            ("/model", "Switch active model"),
            ("/sessions", "Browse sessions"),
            ("/takeover", "Take over session write ownership"),
            ("/share", "Show session sharing status"),
        ]
        .into_iter()
        .map(|(name, description)| CommandDescriptor {
            name: name.to_owned(),
            description: description.to_owned(),
            ..Default::default()
        })
        .collect();
        Self {
            builtins,
            server: Vec::new(),
        }
    }

    pub fn set_server_commands(&mut self, commands: Vec<CommandDescriptor>) {
        self.server = commands;
    }

    /// Visible commands filtered by negotiated server capabilities.
    pub fn visible(&self, caps: &Capabilities) -> Vec<&CommandDescriptor> {
        self.builtins
            .iter()
            .filter(|cmd| match cmd.name.as_str() {
                "/resume" | "/sessions" => caps.session,
                "/clear" => caps.history,
                "/takeover" | "/share" => caps.sharing,
                _ => true,
            })
            .chain(self.server.iter())
            .collect()
    }
}

/// Interactive state for a generic searchable catalog overlay.
#[derive(Clone, Debug)]
pub struct CatalogState {
    pub descriptor: CatalogDescriptor,
    pub items: Vec<CatalogItem>,
    pub query: String,
    pub filtered: Vec<usize>,
    pub selected: usize,
}

impl CatalogState {
    pub fn new(descriptor: CatalogDescriptor, items: Vec<CatalogItem>) -> Self {
        let filtered = (0..items.len()).collect();
        Self {
            descriptor,
            items,
            query: String::new(),
            filtered,
            selected: 0,
        }
    }

    pub fn set_query(&mut self, query: String) {
        self.query = query;
        let needle = self.query.to_lowercase();
        self.filtered = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                needle.is_empty()
                    || item.title.to_lowercase().contains(&needle)
                    || item
                        .subtitle
                        .as_deref()
                        .is_some_and(|s| s.to_lowercase().contains(&needle))
            })
            .map(|(idx, _)| idx)
            .collect();
        self.selected = 0;
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.filtered.is_empty() {
            self.selected = 0;
            return;
        }
        let len = self.filtered.len() as isize;
        self.selected = (self.selected as isize + delta).clamp(0, len - 1) as usize;
    }

    pub fn selected_item(&self) -> Option<&CatalogItem> {
        self.filtered
            .get(self.selected)
            .and_then(|&idx| self.items.get(idx))
    }

    pub fn visible_items(&self) -> Vec<&CatalogItem> {
        self.filtered
            .iter()
            .filter_map(|&idx| self.items.get(idx))
            .collect()
    }
}

/// Interactive state for a generic declarative form.
#[derive(Clone, Debug)]
pub struct FormState {
    pub schema: FormSchema,
    pub values: BTreeMap<String, Value>,
    pub focused: usize,
    pub error: Option<String>,
}

impl FormState {
    pub fn new(schema: FormSchema) -> Self {
        let mut values = BTreeMap::new();
        for field in &schema.fields {
            if let Some(default) = &field.default_value {
                values.insert(field.name.clone(), default.clone());
            }
        }
        Self {
            schema,
            values,
            focused: 0,
            error: None,
        }
    }

    pub fn focus_next(&mut self) {
        if !self.schema.fields.is_empty() {
            self.focused = (self.focused + 1) % self.schema.fields.len();
        }
    }

    pub fn set_focused_text(&mut self, text: String) {
        if let Some(field) = self.schema.fields.get(self.focused) {
            self.values.insert(field.name.clone(), Value::String(text));
            self.error = None;
        }
    }

    pub fn submit(&mut self) -> Result<BTreeMap<String, Value>, String> {
        for field in &self.schema.fields {
            if field.required {
                let missing = match self.values.get(&field.name) {
                    None | Some(Value::Null) => true,
                    Some(Value::String(s)) => s.trim().is_empty(),
                    _ => false,
                };
                if missing {
                    let msg = format!("{} is required", field.label);
                    self.error = Some(msg.clone());
                    return Err(msg);
                }
            }
        }
        Ok(self.values.clone())
    }
}

/// Bounded map of server-pushed panels keyed by `id`.
#[derive(Clone, Debug, Default)]
pub struct PanelStore {
    panels: BTreeMap<String, PanelUpdate>,
}

impl PanelStore {
    pub fn upsert(&mut self, panel: PanelUpdate) {
        if self.panels.len() >= MAX_PANELS && !self.panels.contains_key(&panel.id) {
            if let Some(oldest) = self.panels.keys().next().cloned() {
                self.panels.remove(&oldest);
            }
        }
        self.panels.insert(panel.id.clone(), panel);
    }

    pub fn by_slot(&self, slot: PanelSlot) -> Vec<&PanelUpdate> {
        self.panels.values().filter(|p| p.slot == slot).collect()
    }
}

/// Bounded FIFO queue of transient notifications.
#[derive(Clone, Debug, Default)]
pub struct NoticeQueue {
    items: VecDeque<NoticePayload>,
}

impl NoticeQueue {
    pub fn push(&mut self, notice: NoticePayload) {
        if self.items.len() >= MAX_NOTICES {
            self.items.pop_front();
        }
        self.items.push_back(notice);
    }

    pub fn front(&self) -> Option<&NoticePayload> {
        self.items.front()
    }

    pub fn pop(&mut self) -> Option<NoticePayload> {
        self.items.pop_front()
    }
}
