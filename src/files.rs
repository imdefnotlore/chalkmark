use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub fn home() -> PathBuf {
    if let Some(path) = std::env::var_os("CHALKMARK_HOME") {
        return path.into();
    }
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("chalkmark-data")));
    if let Some(folder) = beside.filter(|folder| folder.is_dir()) {
        return folder;
    }
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if cfg!(windows) {
        var("USERPROFILE").unwrap_or_default().join(".chalkmark")
    } else if cfg!(target_os = "macos") {
        var("HOME").unwrap_or_default().join("Library/Application Support/Chalkmark")
    } else {
        var("XDG_DATA_HOME").unwrap_or_else(|| var("HOME").unwrap_or_default().join(".local/share")).join("chalkmark")
    }
}

pub fn boards() -> PathBuf {
    home().join("boards.json")
}

pub const MODELS: [(&str, &str); 3] = [
    ("claude-opus-5-6", "Opus 5.6, best at messy handwriting"),
    ("claude-sonnet-5-6", "Sonnet 5.6, half the price"),
    ("claude-haiku-5-5", "Haiku 5.5, cheapest and quickest"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub model: String,
    pub level: String,
    pub color: [u8; 3],
    pub picture: Option<PathBuf>,
    pub dim: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { model: MODELS[0].0.into(), level: String::new(), color: [8, 9, 10], picture: None, dim: 0.55 }
    }
}

impl Settings {
    fn path() -> PathBuf {
        home().join("settings.json")
    }

    pub fn load() -> Self {
        let saved = std::fs::read(Self::path()).ok();
        let mut settings: Self = saved.and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default();
        if !MODELS.iter().any(|(id, _)| *id == settings.model) {
            settings.model = MODELS[0].0.into();
        }
        settings.dim = settings.dim.clamp(0.0, 1.0);
        settings
    }

    pub fn save(&self) -> std::io::Result<()> {
        write(&Self::path(), &serde_json::to_vec_pretty(self)?)
    }
}

pub fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let draft = path.with_extension("saving");
    std::fs::write(&draft, data)?;
    std::fs::rename(draft, path)
}

fn slot() -> Result<keyring::Entry, String> {
    keyring::Entry::new("Chalkmark", "Claude API key").map_err(|error| error.to_string())
}

pub fn load_key() -> Option<String> {
    slot().ok()?.get_password().ok().filter(|key| !key.is_empty())
}

pub fn save_key(key: &str) -> Result<(), String> {
    slot()?.set_password(key).map_err(|error| error.to_string())
}

pub fn forget_key() -> Result<(), String> {
    slot()?.delete_credential().map_err(|error| error.to_string())
}
