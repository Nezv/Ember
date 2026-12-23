//! Claude Code hooks → thread status. Every thread is launched with `--settings` holding hooks
//! that pipe the hook's JSON to `POST /hook/<token>` with curl.exe (part of Windows). The command
//! has nothing shell-specific, so it runs the same in Git Bash, PowerShell or cmd.

use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub enum HookEvent {
    /// A session began (also after /clear, with a new id).
    SessionStart { session_id: Option<String> },
    /// The person (or a Master) sent a prompt.
    PromptSubmitted,
    /// The turn ended.
    Stopped,
    /// A permission prompt or a question waits for a person.
    NeedsYou,
    Other,
}

/// What a hook's JSON says.
pub fn parse(body: &[u8]) -> HookEvent {
    let Ok(v) = serde_json::from_slice::<Value>(body) else { return HookEvent::Other };
    match v["hook_event_name"].as_str().unwrap_or("") {
        "SessionStart" => HookEvent::SessionStart { session_id: v["session_id"].as_str().map(String::from) },
        "UserPromptSubmit" => HookEvent::PromptSubmitted,
        "Stop" => HookEvent::Stopped,
        "Notification" => {
            let kind = v["notification_type"].as_str().unwrap_or("");
            let msg = v["message"].as_str().unwrap_or("").to_lowercase();
            // "Claude is waiting for your input" comes after a minute idle: not a question.
            let idle = kind == "idle_prompt" || msg.contains("waiting for your input");
            if !idle && (kind.contains("permission") || kind.contains("elicitation") || msg.contains("permission") || msg.contains("needs your")) {
                HookEvent::NeedsYou
            } else {
                HookEvent::Other
            }
        }
        _ => HookEvent::Other,
    }
}

/// The hook command: the hook's JSON from stdin to the app. Prints nothing (a UserPromptSubmit
/// or SessionStart hook's output would be added to the conversation).
pub fn command(port: u16, token: &str) -> String {
    format!("curl.exe -s -m 5 --data-binary \"@-\" http://127.0.0.1:{port}/hook/{token}")
}

/// The context a thread may grow to before Claude Code compacts it (Nez, 2026-12-05), unless
/// another size was chosen in a message box (`contextWindow`).
pub const CONTEXT_WINDOW: u32 = 256_000;

/// The size as it is offered now: 400k became 480k (D42).
pub fn context_size(saved: u32) -> u32 {
    if saved == 400_000 { 480_000 } else { saved }
}

/// The `--settings` JSON with the hooks and the thread's context window.
pub fn settings_json(port: u16, token: &str, context: u32) -> Value {
    let hook = json!([{ "hooks": [{ "type": "command", "command": command(port, token), "timeout": 10 }] }]);
    json!({ "autoCompactWindow": context, "showThinkingSummaries": true, "hooks": {
        "SessionStart": hook,
        "UserPromptSubmit": hook,
        "Stop": hook,
        "Notification": hook,
    }})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_events_we_use() {
        assert_eq!(parse(br#"{"hook_event_name":"Stop","session_id":"s"}"#), HookEvent::Stopped);
        assert_eq!(parse(br#"{"hook_event_name":"UserPromptSubmit","prompt":"hi"}"#), HookEvent::PromptSubmitted);
        assert_eq!(
            parse(br#"{"hook_event_name":"SessionStart","session_id":"abc","source":"clear"}"#),
            HookEvent::SessionStart { session_id: Some("abc".into()) }
        );
        assert_eq!(parse(br#"{"hook_event_name":"Notification","message":"Claude needs your permission to use Bash"}"#), HookEvent::NeedsYou);
        assert_eq!(parse(br#"{"hook_event_name":"Notification","notification_type":"permission_prompt","message":"x"}"#), HookEvent::NeedsYou);
        assert_eq!(parse(br#"{"hook_event_name":"Notification","message":"Claude is waiting for your input"}"#), HookEvent::Other);
        assert_eq!(parse(b"not json"), HookEvent::Other);
    }

    #[test]
    fn a_thread_compacts_at_the_chosen_context() {
        assert_eq!(settings_json(5000, "abc123", 400_000)["autoCompactWindow"], 400_000);
    }

    #[test]
    fn hook_command_has_nothing_a_shell_would_eat() {
        let c = command(5000, "abc123");
        assert_eq!(c, "curl.exe -s -m 5 --data-binary \"@-\" http://127.0.0.1:5000/hook/abc123");
        for bad in ['&', '|', '?', '$', '\'', '`', ';'] {
            assert!(!c.contains(bad), "{bad}");
        }
        let s = settings_json(5000, "abc123", CONTEXT_WINDOW);
        for ev in ["SessionStart", "UserPromptSubmit", "Stop", "Notification"] {
            assert_eq!(s["hooks"][ev][0]["hooks"][0]["command"], c);
        }
    }
}
