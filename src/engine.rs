// SPDX-License-Identifier: GPL-2.0-or-later
//! What a session with an agent tells the window, whichever engine runs it (the in-app
//! orchestrator over HTTP, or an installed agent over ACP), and the small shared vocabulary of
//! the panel (tool states, tones, time words).

use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct PermOption {
    pub id: String,
    pub name: String,
    /// allow_once, allow_always, reject_once, reject_always.
    pub kind: String,
}

/// What the session tells the window.
#[derive(Clone, Debug)]
pub enum Event {
    /// Starting up: what is happening.
    Status(String),
    /// The session is open.
    Ready { agent: String, version: String, system_prompt: bool },
    /// The models the agent offers (config id, choices as value and name, the current one).
    Models { config: String, choices: Vec<(String, String)>, current: String },
    Text(String),
    Thought(String),
    Tool { id: String, name: String, title: String, kind: String, status: String, detail: String },
    ToolUpdate { id: String, status: Option<String>, title: Option<String>, detail: Option<String> },
    Plan(Vec<(String, String)>),
    Permission { id: Value, name: String, title: String, detail: String, options: Vec<PermOption> },
    /// The session's cost so far, in dollars.
    Cost(f64),
    /// A prompt finished: why it stopped (end_turn, cancelled, max_tokens…) or the error.
    TurnEnd { stop: String, error: Option<String> },
    /// The session could not start.
    Failed(String),
    /// The agent's program ended.
    Closed(String),
}

/// The state of a tool call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolState {
    Pending,
    Running,
    Done,
    Failed,
}

impl ToolState {
    pub fn id(self) -> &'static str {
        match self {
            ToolState::Pending => "pending",
            ToolState::Running => "running",
            ToolState::Done => "done",
            ToolState::Failed => "failed",
        }
    }
    /// The word beside a tool row.
    pub fn word(self) -> &'static str {
        match self {
            ToolState::Pending => crate::t!("in attesa", "waiting"),
            ToolState::Running => crate::t!("in esecuzione", "running"),
            ToolState::Done => crate::t!("completato", "done"),
            ToolState::Failed => crate::t!("non riuscito", "failed"),
        }
    }
}

/// The semantic tones of badges and banners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Working,
    Success,
    Warning,
    Error,
}

impl Tone {
    pub fn id(self) -> &'static str {
        match self {
            Tone::Neutral => "neutral",
            Tone::Working => "working",
            Tone::Success => "success",
            Tone::Warning => "warning",
            Tone::Error => "error",
        }
    }
}

/// How long ago: «12 s fa», «3 min fa», «2 h fa».
pub fn ago(secs: f64) -> String {
    crate::tf!("{} fa", "{} ago", span(secs))
}

/// A duration: «12 s», «3 min», «1 h 5 min».
pub fn span(secs: f64) -> String {
    let s = if secs.is_finite() { secs.max(0.0).floor() } else { 0.0 };
    if s < 60.0 {
        format!("{s:.0} s")
    } else if s < 3600.0 {
        format!("{:.0} min", (s / 60.0).floor())
    } else {
        let h = (s / 3600.0).floor();
        format!("{h:.0} h {:.0} min", ((s - h * 3600.0) / 60.0).floor())
    }
}

/// Text cut to `n` characters with «…».
pub fn clip(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        out.push('…');
    }
    out
}

/// Whether a tool is one of Wire Orchestrator Agent's own, as each agent names it (Claude Code
/// `mcp__wire__x`, Codex `mcp.wire.x`, titles `wire: x`).
pub fn is_wire_tool(name: &str) -> bool {
    ["mcp__wire__", "mcp.wire.", "wire: ", "wire.", "wire_"].iter().any(|p| name.starts_with(p))
}

/// Which option a permission request gets without asking, for a permission policy: `ask`
/// (never), `wire` (the agent's own tools), `all` (everything). None means: ask the person.
pub fn auto_option(policy: &str, name: &str, options: &[PermOption]) -> Option<String> {
    let allow = options.iter().find(|o| o.kind == "allow_once").or_else(|| options.iter().find(|o| o.kind.starts_with("allow")))?;
    let ok = match policy {
        "all" => true,
        "wire" => is_wire_tool(name) || matches!(name, "ToolSearch" | "TodoWrite" | "Task" | "Agent"),
        _ => false,
    };
    ok.then(|| allow.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Vec<PermOption> {
        vec![
            PermOption { id: "allow".into(), name: "Allow".into(), kind: "allow_once".into() },
            PermOption { id: "always".into(), name: "Always".into(), kind: "allow_always".into() },
            PermOption { id: "reject".into(), name: "Reject".into(), kind: "reject_once".into() },
        ]
    }

    #[test]
    fn permissions_follow_the_policy() {
        assert_eq!(auto_option("wire", "mcp__wire__wire_filter", &opts()).as_deref(), Some("allow"));
        assert_eq!(auto_option("ask", "mcp__wire__wire_filter", &opts()), None);
        assert_eq!(auto_option("wire", "Bash", &opts()), None);
        assert_eq!(auto_option("all", "Bash", &opts()).as_deref(), Some("allow"));
        assert_eq!(auto_option("wire", "mcp.wire.wire_status", &opts()).as_deref(), Some("allow"));
        assert!(!is_wire_tool("mcp__other__wire_status") && !is_wire_tool("Read"));
        assert_eq!(ago(12.4), "12 s fa");
        assert_eq!(span(75.0), "1 min");
    }
}
