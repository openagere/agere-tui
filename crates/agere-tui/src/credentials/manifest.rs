//! The credentials manifest (`docs/credentials-manifest.md`): which variable
//! holds the active provider's API key and which keyring services hold it,
//! as the backend last resolved its effective config. Read before any app
//! server runs, so a launch knows at once whether it opens onboarding. The
//! client only reads it; the backend writes it.

use std::io::Read;
use std::path::{Path, PathBuf};

use toml_edit::DocumentMut;

use crate::utils::paths;

/// The manifest's file name under the home directory (`AGERE_HOME`).
pub const FILE_NAME: &str = "credentials-manifest.toml";
/// The only format version this client understands.
const VERSION: i64 = 1;
/// A larger file is not a manifest: it is ignored before parsing.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// What the manifest says about the active provider's credential.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// The provider's name, for logs only.
    pub provider: Option<String>,
    /// The variable holding the key; empty when the provider needs none.
    pub api_key_env_var: String,
    /// The keyring services to read, in order; `None` for the defaults.
    pub keyring_services: Option<Vec<String>>,
}

impl Manifest {
    /// Whether the active provider needs no API key at all.
    pub fn needs_no_key(&self) -> bool {
        self.api_key_env_var.is_empty()
    }
}

/// The manifest under the home directory, or `None` when it is absent,
/// unreadable, too large, of an unknown version, or malformed.
pub fn load() -> Option<Manifest> {
    load_from(&path()?)
}

/// Where the manifest lives.
pub fn path() -> Option<PathBuf> {
    paths::agere_home().map(|home| paths::expand_tilde(&home).join(FILE_NAME))
}

/// [`load`] for the file at `path`.
pub fn load_from(path: &Path) -> Option<Manifest> {
    let file = std::fs::File::open(path).ok()?;
    let mut text = String::new();
    // One byte past the limit tells a file that is too large from one that fits.
    file.take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() as u64 > MAX_FILE_BYTES {
        tracing::debug!(path = %path.display(), "credentials manifest too large; ignored");
        return None;
    }
    let manifest = parse(&text);
    if manifest.is_none() {
        tracing::debug!(path = %path.display(), "credentials manifest unusable; ignored");
    }
    manifest
}

/// Parse a manifest's text; `None` unless it is a version this client knows
/// with a string `api_key_env_var`.
pub fn parse(text: &str) -> Option<Manifest> {
    let doc = text.parse::<DocumentMut>().ok()?;
    if doc.get("version")?.as_integer()? != VERSION {
        return None;
    }
    let api_key_env_var = doc.get("api_key_env_var")?.as_str()?.trim().to_owned();
    let provider = doc
        .get("provider")
        .and_then(|item| item.as_str())
        .map(str::to_owned);
    let keyring_services = match doc.get("keyring_services") {
        None => None,
        Some(item) => {
            let services: Vec<String> = item
                .as_array()?
                .iter()
                .map(|service| service.as_str().map(str::to_owned))
                .collect::<Option<_>>()?;
            Some(services)
        }
    };
    Some(Manifest {
        provider,
        api_key_env_var,
        keyring_services,
    })
}
