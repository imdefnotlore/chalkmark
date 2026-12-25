use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

const FILE: &str = "claude_desktop_config.json";

fn folders() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") {
        return vec![var("HOME").join("Library/Application Support/Claude")];
    }
    if !cfg!(windows) {
        return vec![var("HOME").join(".config/Claude")];
    }
    let local = var("LOCALAPPDATA");
    let mut all = vec![var("APPDATA").join("Claude")];
    all.extend(matching(&local.join("Packages")).into_iter().map(|path| path.join("LocalCache/Roaming/Claude")));
    all.extend(matching(&local.join("Claude-Data")));
    all
}

fn matching(parent: &Path) -> Vec<PathBuf> {
    let ours = |entry: &std::fs::DirEntry| entry.file_name().to_string_lossy().to_lowercase().starts_with("claude_");
    let entries = std::fs::read_dir(parent).into_iter().flatten().flatten();
    entries.filter(ours).map(|entry| entry.path()).filter(|path| path.is_dir()).collect()
}

fn read(path: &Path) -> Result<Map<String, Value>, String> {
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(error) => return Err(error.to_string()),
    };
    let raw = raw.trim_start_matches('\u{feff}');
    if raw.trim().is_empty() {
        return Ok(Map::new());
    }
    serde_json::from_str(raw).map_err(|_| "Claude's settings file isn't valid JSON, so it was left alone.".to_owned())
}

fn change(folder: &Path, program: Option<&Path>) -> Result<(), String> {
    let path = folder.join(FILE);
    let mut config = read(&path)?;
    let servers = config.entry("mcpServers").or_insert_with(|| json!({}));
    let servers = servers.as_object_mut().ok_or("Claude's settings file looks unusual, so it was left alone.")?;
    match program {
        Some(program) => servers.insert("chalkmark".into(), json!({ "command": program, "args": ["mcp"] })),
        None => servers.remove("chalkmark"),
    };
    if path.exists() {
        std::fs::copy(&path, folder.join("claude_desktop_config.before-chalkmark.json")).map_err(|e| e.to_string())?;
    }
    let raw = serde_json::to_vec_pretty(&config).map_err(|error| error.to_string())?;
    crate::files::write(&path, &raw).map_err(|error| error.to_string())
}

pub fn connected() -> bool {
    let program = std::env::current_exe().unwrap_or_default();
    let mut found = folders().into_iter().filter(|folder| folder.is_dir()).peekable();
    found.peek().is_some()
        && found.all(|folder| {
            let config = read(&folder.join(FILE)).unwrap_or_default();
            let command = config.get("mcpServers").and_then(|servers| servers["chalkmark"]["command"].as_str());
            command.map(Path::new) == Some(program.as_path())
        })
}

pub fn connect(on: bool) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let found: Vec<PathBuf> = folders().into_iter().filter(|folder| folder.is_dir()).collect();
    if found.is_empty() {
        return Err("Couldn't find the Claude desktop app. Install it, open it once, then try again.".into());
    }
    found.iter().try_for_each(|folder| change(folder, on.then_some(program.as_path())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_claude_folder() {
        let parent = std::env::temp_dir().join(format!("chalkmark-{}", crate::board::store::uid()));
        std::fs::create_dir_all(parent.join("claude_abc")).unwrap();
        std::fs::create_dir_all(parent.join("Other_abc")).unwrap();
        std::fs::write(parent.join("claude_notes.txt"), "").unwrap();
        assert_eq!(matching(&parent), [parent.join("claude_abc")]);
        assert!(matching(&parent.join("missing")).is_empty());
        std::fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn keeps_other_settings() {
        let folder = std::env::temp_dir().join(format!("chalkmark-{}", crate::board::store::uid()));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join(FILE);
        std::fs::write(&path, "\u{feff}{\"theme\":\"dark\",\"mcpServers\":{\"other\":{\"command\":\"x\"}}}").unwrap();
        change(&folder, Some(Path::new("board"))).unwrap();
        let config = read(&path).unwrap();
        assert_eq!(config["theme"], "dark");
        assert_eq!(config["mcpServers"]["other"]["command"], "x");
        assert_eq!(config["mcpServers"]["chalkmark"]["args"][0], "mcp");
        change(&folder, None).unwrap();
        assert!(read(&path).unwrap()["mcpServers"].get("chalkmark").is_none());
        std::fs::write(&path, "{broken").unwrap();
        assert!(change(&folder, Some(Path::new("board"))).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{broken");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
