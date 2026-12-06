// SPDX-License-Identifier: GPL-2.0-or-later
//! Where the services' keys live: the macOS Keychain (service «Wire Orchestrator Agent», one
//! account per agent); on Windows and Linux a private file in the settings folder (keys.json,
//! owner-only where the system allows it). An environment variable also works (api.rs).

use std::process::{Command, Stdio};

pub const KEYCHAIN_SERVICE: &str = "Wire Orchestrator Agent";

#[cfg(target_os = "macos")]
pub fn get(id: &str) -> Option<String> {
    let out = Command::new("/usr/bin/security").args(["find-generic-password", "-s", KEYCHAIN_SERVICE, "-a", id, "-w"]).stderr(Stdio::null()).output().ok()?;
    let k = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !k.is_empty()).then_some(k)
}

#[cfg(target_os = "macos")]
pub fn set(id: &str, key: &str) -> Result<(), String> {
    let out = Command::new("/usr/bin/security").args(["add-generic-password", "-U", "-s", KEYCHAIN_SERVICE, "-a", id, "-w", key.trim()]).stdout(Stdio::null()).stderr(Stdio::piped()).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(crate::tf!("il Portachiavi non ha salvato la chiave ({})", "the Keychain did not save the key ({})", String::from_utf8_lossy(&out.stderr).trim())) }
}

#[cfg(target_os = "macos")]
pub fn delete(id: &str) {
    let _ = Command::new("/usr/bin/security").args(["delete-generic-password", "-s", KEYCHAIN_SERVICE, "-a", id]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

#[cfg(not(target_os = "macos"))]
fn file() -> std::path::PathBuf {
    crate::state::support_dir().join("keys.json")
}

#[cfg(not(target_os = "macos"))]
fn read_all() -> serde_json::Map<String, serde_json::Value> {
    std::fs::read(file()).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

#[cfg(not(target_os = "macos"))]
fn write_all(m: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let p = file();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(&p, serde_json::to_vec_pretty(m).unwrap_or_default()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
    let _ = Command::new("true").stdout(Stdio::null()).status();
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn get(id: &str) -> Option<String> {
    read_all().get(id).and_then(|v| v.as_str()).map(str::to_owned).filter(|k| !k.is_empty())
}

#[cfg(not(target_os = "macos"))]
pub fn set(id: &str, key: &str) -> Result<(), String> {
    let mut m = read_all();
    m.insert(id.to_owned(), serde_json::Value::String(key.trim().to_owned()));
    write_all(&m)
}

#[cfg(not(target_os = "macos"))]
pub fn delete(id: &str) {
    let mut m = read_all();
    m.remove(id);
    let _ = write_all(&m);
}

/// Where the keys go, in words (for the settings).
pub fn place() -> &'static str {
    if cfg!(target_os = "macos") { crate::t!("Portachiavi", "Keychain") } else { crate::t!("file privato delle chiavi", "private key file") }
}
