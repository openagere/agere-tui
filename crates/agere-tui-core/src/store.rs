//! Pure `Store`, `Action`, `Effect`, and `reduce` transition function.

use std::collections::BTreeMap;

use agere_protocol::{
    Branding, Capabilities, CatalogDescriptor, CatalogItem, CommandDescriptor, FormSchema,
    NoticeLevel, NoticePayload, PanelUpdate, SharingMode, SharingRole,
};
use serde_json::Value;

use crate::geom::HitMap;
use crate::primitives::{CatalogState, CommandRegistry, FormState, NoticeQueue, PanelStore};
use crate::sharing::{SeqDecision, SharingState};

/// Root pure presentation state owned by `agere-tui-core`.
#[derive(Clone, Debug)]
pub struct Store {
    pub branding: Branding,
    pub capabilities: Capabilities,
    pub sharing: SharingState,
    pub commands: CommandRegistry,
    pub catalog: Option<CatalogState>,
    pub form: Option<FormState>,
    pub panels: PanelStore,
    pub notices: NoticeQueue,
    pub hit_map: HitMap,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            branding: Branding::default(),
            capabilities: Capabilities::default(),
            sharing: SharingState::default(),
            commands: CommandRegistry::with_builtins(),
            catalog: None,
            form: None,
            panels: PanelStore::default(),
            notices: NoticeQueue::default(),
            hit_map: HitMap::default(),
        }
    }
}

/// Pure input events reduced into [`Store`] mutations and [`Effect`]s.
#[derive(Clone, Debug)]
pub enum Action {
    Initialized {
        branding: Branding,
        capabilities: Capabilities,
        sharing_mode: SharingMode,
        sharing_role: SharingRole,
    },
    SetServerCommands(Vec<CommandDescriptor>),
    OpenCatalog {
        descriptor: CatalogDescriptor,
        items: Vec<CatalogItem>,
    },
    CatalogSearch(String),
    CatalogMove(isize),
    CloseCatalog,
    OpenForm(FormSchema),
    FormInput(String),
    FormFocusNext,
    FormSubmit,
    CloseForm,
    UpsertPanel(PanelUpdate),
    PushNotice(NoticePayload),
    DismissNotice,
    SeqReceived(u64),
    ForbiddenNotHolder {
        holder: Option<String>,
    },
    SessionParked,
    RequestTakeover,
    TakeoverGranted,
    AttemptWrite,
    SetHitMap(HitMap),
}

/// Side effects emitted by [`reduce`] for the shell/runtime to execute.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    RequestResync,
    RequestTakeover,
    SubmitForm(BTreeMap<String, Value>),
    NotifyBlockedReadOnly,
}

/// Pure transition function: `Action -> (&mut Store) -> Vec<Effect>`.
pub fn reduce(store: &mut Store, action: Action) -> Vec<Effect> {
    match action {
        Action::Initialized {
            branding,
            capabilities,
            sharing_mode,
            sharing_role,
        } => {
            store.branding = branding;
            store.capabilities = capabilities;
            store.sharing.mode = sharing_mode;
            store.sharing.role = sharing_role;
            Vec::new()
        }
        Action::SetServerCommands(commands) => {
            store.commands.set_server_commands(commands);
            Vec::new()
        }
        Action::OpenCatalog { descriptor, items } => {
            store.catalog = Some(CatalogState::new(descriptor, items));
            Vec::new()
        }
        Action::CatalogSearch(query) => {
            if let Some(catalog) = &mut store.catalog {
                catalog.set_query(query);
            }
            Vec::new()
        }
        Action::CatalogMove(delta) => {
            if let Some(catalog) = &mut store.catalog {
                catalog.move_selection(delta);
            }
            Vec::new()
        }
        Action::CloseCatalog => {
            store.catalog = None;
            Vec::new()
        }
        Action::OpenForm(schema) => {
            store.form = Some(FormState::new(schema));
            Vec::new()
        }
        Action::FormInput(text) => {
            if let Some(form) = &mut store.form {
                form.set_focused_text(text);
            }
            Vec::new()
        }
        Action::FormFocusNext => {
            if let Some(form) = &mut store.form {
                form.focus_next();
            }
            Vec::new()
        }
        Action::FormSubmit => {
            if let Some(form) = &mut store.form {
                if let Ok(values) = form.submit() {
                    store.form = None;
                    return vec![Effect::SubmitForm(values)];
                }
            }
            Vec::new()
        }
        Action::CloseForm => {
            store.form = None;
            Vec::new()
        }
        Action::UpsertPanel(panel) => {
            store.panels.upsert(panel);
            Vec::new()
        }
        Action::PushNotice(notice) => {
            store.notices.push(notice);
            Vec::new()
        }
        Action::DismissNotice => {
            store.notices.pop();
            Vec::new()
        }
        Action::SeqReceived(seq) => match store.sharing.apply_seq(seq) {
            SeqDecision::Resync => vec![Effect::RequestResync],
            SeqDecision::Apply | SeqDecision::Duplicate => Vec::new(),
        },
        Action::ForbiddenNotHolder { holder } => {
            store.sharing.on_forbidden_not_holder(holder);
            store.notices.push(NoticePayload {
                level: NoticeLevel::Warn,
                message: "Session is read-only; run /takeover to take write ownership.".into(),
                ..Default::default()
            });
            Vec::new()
        }
        Action::SessionParked => {
            store.sharing.on_parked();
            Vec::new()
        }
        Action::RequestTakeover => vec![Effect::RequestTakeover],
        Action::TakeoverGranted => {
            store.sharing.on_takeover_granted();
            Vec::new()
        }
        Action::AttemptWrite => {
            if store.sharing.is_read_only() {
                vec![Effect::NotifyBlockedReadOnly]
            } else {
                Vec::new()
            }
        }
        Action::SetHitMap(hit_map) => {
            store.hit_map = hit_map;
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests;
