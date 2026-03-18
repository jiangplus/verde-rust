use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub homeserver_url: String,
    pub user_id: String,
    pub access_token: String,
    pub device_id: String,
}

pub fn session_path() -> PathBuf {
    dirs::home_dir()
        .expect("Could not find home directory")
        .join(".verde")
        .join("session.json")
}

pub fn load_session() -> Result<Session> {
    let path = session_path();
    let data = std::fs::read_to_string(&path)
        .with_context(|| format!("No session found at {}. Please login first.", path.display()))?;
    let session: Session = serde_json::from_str(&data).context("Failed to parse session file")?;
    Ok(session)
}

pub fn save_session(session: &Session) -> Result<()> {
    let path = session_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).context("Failed to create session directory")?;
    }
    let data = serde_json::to_string_pretty(session).context("Failed to serialize session")?;
    std::fs::write(&path, &data).with_context(|| format!("Failed to write session to {}", path.display()))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(&path, perms).context("Failed to set session file permissions")?;
    }

    Ok(())
}

pub fn delete_session() -> Result<()> {
    let path = session_path();
    if path.exists() {
        std::fs::remove_file(&path).with_context(|| format!("Failed to delete session file at {}", path.display()))?;
    }
    Ok(())
}
