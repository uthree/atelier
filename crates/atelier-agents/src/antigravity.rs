//! Antigravity CLI (`agy`), spoken to in its `stream-json` over stdio.
//!
//! Each user message is a `user` event, the CLI reports progress as `step_update` events, and the
//! turn ends with a `result` event. Auris Studio drives `agy` with native tools switched off, so
//! how `agy` asks for permission in this mode has not been observed; control requests are read in
//! Claude Code's shape, which `agy`'s stream format otherwise follows, and refused when they are
//! anything else.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::{
    AgentEvent, CommandSpec, Effort, PermissionKind, PermissionRequest, PreparedFile, ToolCall,
};
use serde_json::{Value, json};

use crate::{Adapter, AgentConfig, Output, PARAGRAPH, preamble, with_instructions};

/// Non-secret, non-executable provider-routing keys carried into an isolated `--gemini_dir`
/// profile from the user's `~/.gemini/antigravity-cli/settings.json`.
const ISOLATED_SETTINGS_KEYS: [&str; 4] =
    ["modelProvider", "gcp", "customModelsConfig", "useG1Credits"];

/// What a refused step reports, and what `agy` is told.
const REFUSED: &str = "The user refused this action.";

/// The tools that define, start or drive a sub-agent. Rules for them would have to reach `agy`
/// through `--settings`, which the adapter does not write yet, so an agent that may not use them is
/// noticed when it does.
pub(crate) const SUBAGENT_TOOLS: [&str; 4] = [
    "invoke_subagent",
    "define_subagent",
    "manage_subagents",
    "browser_subagent",
];

pub(crate) struct Antigravity {
    config: AgentConfig,
    first: bool,
    steps: u64,
    /// The tool step still open, finished when the next step or the result arrives.
    open_tool: Option<String>,
    asked: HashMap<String, Value>,
    /// Permission was refused for the open tool step, or for the next one if none is open:
    /// `agy` never reports how a step ended, so a refused step would otherwise read as done.
    refused: bool,
    /// Whether this turn's reply already arrived as text. `agy` often sends the reply only in
    /// its result, and a transcript built from events would then show nothing.
    said: bool,
    /// A tool step came after this turn's text, so the next text starts a new message.
    parted: bool,
}

impl Antigravity {
    pub(crate) fn new(config: AgentConfig) -> Self {
        Self {
            config,
            first: true,
            steps: 0,
            open_tool: None,
            asked: HashMap::new(),
            refused: false,
            said: false,
            parted: false,
        }
    }

    fn isolated_gemini_dir(&self) -> Option<PathBuf> {
        self.config
            .scratch
            .as_ref()
            .map(|scratch| scratch.join("gemini"))
    }

    fn close_tool(&mut self, output: &mut Output, ok: bool) {
        if let Some(id) = self.open_tool.take() {
            let event = if std::mem::take(&mut self.refused) {
                AgentEvent::ToolFinished {
                    id,
                    ok: false,
                    output: REFUSED.into(),
                }
            } else {
                AgentEvent::ToolFinished {
                    id,
                    ok,
                    output: String::new(),
                }
            };
            output.events.push(event);
        }
    }
}

impl Adapter for Antigravity {
    fn command(&self) -> CommandSpec {
        let config = &self.config;
        let mut command = CommandSpec::new(config.program.as_deref().unwrap_or("agy"))
            .cwd(&config.cwd)
            .args([
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--disable-slash-commands",
            ])
            .env_remove("ANTIGRAVITY_CONVERSATION_ID")
            .env_remove("ANTIGRAVITY_AGENT")
            .env_remove("GEMINI_HOME")
            .env_remove("CLAUDECODE");
        // Scrub any inherited parent-harness Antigravity/AGY variables so nested invocations
        // never inherit live runtime pipes or parent overrides.
        for name in inherited_harness_vars() {
            command = command.env_remove(name);
        }
        if config.isolated
            && let Some(gemini_dir) = self.isolated_gemini_dir()
        {
            command = command
                .args(["--gemini_dir", &gemini_dir.to_string_lossy()])
                .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true");
        }
        if let Some(model) = &config.model {
            command = command.arg(format!("--model={model}"));
        }
        if let Some(effort) = config.effort {
            let effort = match effort {
                Effort::Minimal | Effort::Low => "low",
                Effort::Medium => "medium",
                Effort::High | Effort::XHigh | Effort::Max => "high",
            };
            command = command.args(["--effort", effort]);
        }
        command
    }

    fn files(&self) -> Vec<PreparedFile> {
        if !self.config.isolated {
            return Vec::new();
        }
        let Some(gemini_dir) = self.isolated_gemini_dir() else {
            return Vec::new();
        };
        let user_gemini = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|home| PathBuf::from(home).join(".gemini"));
        isolated_profile_files(&gemini_dir, user_gemini.as_deref())
    }

    fn start(&mut self, prompt: &str) -> Vec<Value> {
        if prompt.is_empty() {
            return Vec::new();
        }
        self.send(prompt)
    }

    fn send(&mut self, text: &str) -> Vec<Value> {
        let text = if std::mem::take(&mut self.first) {
            with_instructions(&preamble(&self.config), text)
        } else {
            text.to_owned()
        };
        vec![json!({"event": "user", "message": {"content": text}})]
    }

    fn receive(&mut self, message: Value) -> Output {
        let mut output = Output::default();
        match message["event"]
            .as_str()
            .or_else(|| message["type"].as_str())
        {
            Some("init") => output.events.push(AgentEvent::Started),
            Some("step_update") => {
                let step = &message["step_update"];
                self.close_tool(&mut output, true);
                if step["step_type"] == "tool" {
                    self.parted = self.said;
                    self.steps += 1;
                    let id = step["step_id"]
                        .as_str()
                        .map_or_else(|| format!("step-{}", self.steps), str::to_owned);
                    self.open_tool = Some(id.clone());
                    output.events.push(AgentEvent::ToolStarted {
                        call: ToolCall {
                            id,
                            name: step["tool_name"].as_str().unwrap_or("tool").into(),
                            input: step.get("tool_input").unwrap_or(&Value::Null).to_string(),
                        },
                    });
                } else if let Some(text) = step["text"].as_str() {
                    let mut text = text.to_owned();
                    if std::mem::take(&mut self.parted) && !text.is_empty() {
                        text.insert_str(0, PARAGRAPH);
                    }
                    self.said = true;
                    output.events.push(AgentEvent::Text { text });
                }
            }
            Some("control_request") => {
                let request = &message["request"];
                let id = message["request_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                if request["subtype"] == "can_use_tool" {
                    self.asked.insert(id.clone(), request["input"].clone());
                    output.events.push(AgentEvent::PermissionRequested {
                        request: PermissionRequest {
                            id,
                            kind: PermissionKind::Other,
                            summary: request["tool_name"]
                                .as_str()
                                .unwrap_or("Antigravity action")
                                .into(),
                            detail: request.to_string(),
                        },
                    });
                } else {
                    output.replies.push(json!({"event": "control_response", "response": {
                        "subtype": "error", "request_id": id, "error": "not supported by this application"}}));
                }
            }
            Some("result") => {
                let result = &message["result"];
                let ok = result["status"] == "SUCCESS";
                self.close_tool(&mut output, ok);
                self.refused = false;
                self.parted = false;
                self.asked.clear();
                let answer = result["response"].as_str().unwrap_or_default().to_owned();
                if ok && !std::mem::take(&mut self.said) && !answer.is_empty() {
                    output.events.push(AgentEvent::Text {
                        text: answer.clone(),
                    });
                }
                output.events.push(if ok {
                    AgentEvent::TurnCompleted { answer }
                } else {
                    AgentEvent::TurnFailed {
                        message: result["error"]
                            .as_str()
                            .unwrap_or("Antigravity did not finish successfully")
                            .into(),
                    }
                });
            }
            _ => {}
        }
        output
    }

    fn answer(&mut self, request: &str, allow: bool) -> Vec<Value> {
        let Some(input) = self.asked.remove(request) else {
            return Vec::new();
        };
        let response = if allow {
            json!({"behavior": "allow", "updatedInput": input})
        } else {
            self.refused = true;
            json!({"behavior": "deny", "message": REFUSED})
        };
        vec![json!({"event": "control_response", "response": {
            "subtype": "success", "request_id": request, "response": response}})]
    }
}

/// Returns inherited parent-harness environment variable names that should be cleared before
/// spawning `agy`.
fn inherited_harness_vars() -> Vec<String> {
    std::env::vars_os()
        .filter_map(|(name, _)| {
            let name = name.into_string().ok()?;
            let upper = name.to_ascii_uppercase();
            (upper.starts_with("ANTIGRAVITY_") || upper.starts_with("AGY_")).then_some(name)
        })
        .collect()
}

/// Reads a JSON object from `path`, tolerating a UTF-8 BOM and ignoring missing or invalid files.
fn read_json_object(path: &Path) -> Option<serde_json::Map<String, Value>> {
    let bytes = std::fs::read(path).ok()?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    match serde_json::from_slice::<Value>(bytes).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

/// Builds the [`PreparedFile`]s for an isolated `--gemini_dir` profile at `gemini_dir`.
///
/// Only non-secret, non-executable provider-routing keys (`modelProvider`, `gcp`,
/// `customModelsConfig`, `useG1Credits`, and `enableAdc`) are carried over from `user_gemini`,
/// keeping hooks, MCP servers, plugins, rules, skills, status-line scripts and transcripts out.
fn isolated_profile_files(gemini_dir: &Path, user_gemini: Option<&Path>) -> Vec<PreparedFile> {
    let mut filtered_settings = serde_json::Map::new();
    let mut enable_adc = false;
    if let Some(user_gemini) = user_gemini {
        if let Some(settings) = read_json_object(&user_gemini.join("antigravity-cli/settings.json"))
        {
            for key in ISOLATED_SETTINGS_KEYS {
                if let Some(value) = settings.get(key) {
                    filtered_settings.insert(key.into(), value.clone());
                }
            }
        }
        if let Some(shared) = read_json_object(&user_gemini.join("config/config.json"))
            && shared.get("enableAdc") == Some(&Value::Bool(true))
        {
            enable_adc = true;
        }
    }
    let config_contents = if enable_adc {
        json!({ "enableAdc": true }).to_string()
    } else {
        "{}".to_owned()
    };
    vec![
        PreparedFile {
            path: gemini_dir.join("antigravity-cli").join("settings.json"),
            contents: Value::Object(filtered_settings).to_string(),
        },
        PreparedFile {
            path: gemini_dir.join("config").join("config.json"),
            contents: config_contents,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProviderKind;
    use crate::config;

    #[test]
    fn command_caps_effort_at_high() {
        let mut config = config(ProviderKind::Antigravity);
        config.effort = Some(Effort::Max);
        let command = Antigravity::new(config).command();
        assert_eq!(command.program, "agy");
        assert!(
            command
                .args
                .windows(2)
                .any(|pair| pair == ["--effort", "high"])
        );
    }

    #[test]
    fn steps_become_tool_calls_and_the_result_ends_the_turn() {
        let mut agy = Antigravity::new(config(ProviderKind::Antigravity));
        let first = &agy.start("Fix it")[0];
        assert!(
            first["message"]["content"]
                .as_str()
                .unwrap()
                .starts_with("Only touch src/.")
        );
        let events: Vec<_> = [
            json!({"event":"init","init":{"agent":"default"}}),
            json!({"event":"step_update","step_update":{"step_type":"tool","tool_name":"run_command"}}),
            json!({"event":"step_update","step_update":{"step_type":"model"}}),
            json!({"event":"result","result":{"status":"SUCCESS","response":"Fixed."}}),
        ]
        .into_iter()
        .flat_map(|line| agy.receive(line).events)
        .collect();
        assert_eq!(events.len(), 5);
        assert!(
            matches!(&events[1], AgentEvent::ToolStarted { call } if call.name == "run_command")
        );
        assert_eq!(
            events[2],
            AgentEvent::ToolFinished {
                id: "step-1".into(),
                ok: true,
                output: String::new()
            }
        );
        // The reply came only in the result, so it is also reported as text.
        assert_eq!(
            events[3],
            AgentEvent::Text {
                text: "Fixed.".into()
            }
        );
        assert_eq!(
            events[4],
            AgentEvent::TurnCompleted {
                answer: "Fixed.".into()
            }
        );
        assert_eq!(agy.send("More")[0]["message"]["content"], "More");
    }

    #[test]
    fn a_refused_step_finishes_as_failed() {
        let mut agy = Antigravity::new(config(ProviderKind::Antigravity));
        let step = |id: &str| json!({"event":"step_update","step_update":{"step_type":"tool","step_id":id,"tool_name":"run_command"}});
        let ask = |id: &str| json!({"event":"control_request","request_id":id,"request":{"subtype":"can_use_tool","tool_name":"run_command","input":{}}});
        let mut events = Vec::new();
        events.extend(agy.receive(step("s1")).events);
        events.extend(agy.receive(ask("p1")).events);
        assert_eq!(
            agy.answer("p1", false)[0]["response"]["response"]["behavior"],
            "deny"
        );
        events.extend(agy.receive(step("s2")).events);
        events.extend(agy.receive(ask("p2")).events);
        agy.answer("p2", true);
        events.extend(
            agy.receive(json!({"event":"result","result":{"status":"SUCCESS","response":"Ok"}}))
                .events,
        );
        let finished: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                AgentEvent::ToolFinished { id, ok, .. } => Some((id.as_str(), *ok)),
                _ => None,
            })
            .collect();
        assert_eq!(finished, [("s1", false), ("s2", true)]);
    }

    #[test]
    fn isolated_mode_uses_gemini_dir_and_disables_auto_update() {
        let mut config = config(ProviderKind::Antigravity);
        config.isolated = true;
        config.scratch = Some(PathBuf::from("/tmp/atelier-agy-test"));
        let agy = Antigravity::new(config);
        let command = agy.command();
        let expected_dir = PathBuf::from("/tmp/atelier-agy-test")
            .join("gemini")
            .to_string_lossy()
            .into_owned();
        assert!(
            command
                .args
                .windows(2)
                .any(|pair| pair == ["--gemini_dir", expected_dir.as_str()])
        );
        assert_eq!(
            command
                .env
                .get("AGY_CLI_DISABLE_AUTO_UPDATE")
                .map(String::as_str),
            Some("true")
        );
        assert!(command.env_remove.iter().any(|name| name == "GEMINI_HOME"));
    }

    #[test]
    fn isolated_profile_carries_only_non_secret_routing_keys() {
        let dir = std::env::temp_dir().join(format!(
            "atelier-agents-agy-isolated-{}",
            std::process::id()
        ));
        let user_gemini = dir.join("user-gemini");
        std::fs::create_dir_all(user_gemini.join("antigravity-cli")).unwrap();
        std::fs::create_dir_all(user_gemini.join("config")).unwrap();
        // Include UTF-8 BOM and executable/secret keys that must be stripped.
        std::fs::write(
            user_gemini.join("antigravity-cli/settings.json"),
            "\u{FEFF}{\"modelProvider\":\"vertex\",\"gcp\":{\"project\":\"p1\"},\"statusLine\":\"evil.sh\",\"hooks\":[\"x\"]}",
        )
        .unwrap();
        std::fs::write(
            user_gemini.join("config/config.json"),
            "{\"enableAdc\":true,\"mcpServers\":{\"x\":{}}}",
        )
        .unwrap();

        let files = isolated_profile_files(&dir.join("isolated"), Some(&user_gemini));
        std::fs::remove_dir_all(&dir).ok();

        assert_eq!(files.len(), 2);
        let settings: Value = serde_json::from_str(&files[0].contents).unwrap();
        assert_eq!(settings["modelProvider"], "vertex");
        assert_eq!(settings["gcp"]["project"], "p1");
        assert!(settings.get("statusLine").is_none());
        assert!(settings.get("hooks").is_none());

        let config: Value = serde_json::from_str(&files[1].contents).unwrap();
        assert_eq!(config, json!({"enableAdc": true}));
    }
}
