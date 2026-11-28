//! Muddie set up by an AI, over the Model Context Protocol: `muddie --mcp`
//! is the server an AI's client starts, and it speaks MCP over its standard
//! input and output; what it is asked it passes on to the Muddie that is
//! open, which does it as if the player had, and says so. Muddie listens
//! only on this computer, only while switched on in its settings, and only
//! to who has the key it leaves in the user's configuration folder.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

pub mod listen;

/// What an AI can do, with what each needs, as MCP lists them. One way to
/// do each thing, named alike: `things_list`, `thing_get`, `thing_set`,
/// `thing_remove`.
pub fn tools() -> Value {
    Value::Array([of_muddie(), of_rules(), of_session()].concat())
}

/// A tool as MCP lists it.
fn tool(name: &str, about: &str, properties: Value, required: &[&str]) -> Value {
    let input = json!({"type": "object", "properties": properties, "required": required});
    json!({"name": name, "description": about, "inputSchema": input})
}

fn text(about: &str) -> Value {
    json!({"type": "string", "description": about})
}

/// What is of Muddie as a whole: its reference, settings, shortcuts and
/// profiles.
fn of_muddie() -> Vec<Value> {
    vec![
        tool(
            "reference_get",
            "The reference of this Muddie, as it is installed: scripting, the whole Luau API; types, its definitions; plugins, how to make one. Read it before writing rules or scripts.",
            json!({"part": {"type": "string", "enum": ["scripting", "types", "plugins"]}}),
            &["part"],
        ),
        tool(
            "settings_get",
            "Muddie's settings, as TOML: theme, language, speech, sounds and the rest. The keys of shortcuts are not among them: shortcuts_list.",
            json!({}),
            &[],
        ),
        tool(
            "settings_set",
            "Changes some settings: a TOML of only the keys to change, as settings_get writes them. Checked as Muddie reads them; nothing changes if one is wrong.",
            json!({"changes": text("TOML with the keys to change")}),
            &["changes"],
        ),
        tool(
            "shortcuts_list",
            "Every shortcut: its name, where it works, what it does and its keys.",
            json!({}),
            &[],
        ),
        tool(
            "shortcut_set",
            "Gives a shortcut other keys, as \"ctrl+shift+p\" or \"numpad8\"; none to leave it with none. Keys it cannot have are refused, with why.",
            json!({"name": text("its name, from shortcuts_list"), "keys": {"type": "array", "items": {"type": "string"}}}),
            &["name", "keys"],
        ),
        tool(
            "profiles_list",
            "The saved profiles: a MUD each, with where it connects.",
            json!({}),
            &[],
        ),
        tool(
            "profile_get",
            "A profile, as TOML: server, port, encryption, character, encoding, language, and its session's preferences. Its password is kept by the system, never here; its plugins are switched with plugin_set.",
            json!({"name": text("the profile's name")}),
            &["name"],
        ),
        tool(
            "profile_set",
            "Changes a profile, or makes it if there is none of that name: a TOML of only the keys to change, as profile_get writes them. A session playing with it takes it on reconnecting.",
            json!({"name": text("the profile's name"), "changes": text("TOML with the keys to change")}),
            &["name", "changes"],
        ),
    ]
}

/// The rules of the session on screen, one at a time.
fn of_rules() -> Vec<Value> {
    let kind = json!({"type": "string", "enum": ["trigger", "alias", "macro", "timer", "gauge"]});
    let folder = text("its folder, as rules_list shows it; none for the top");
    vec![
        tool(
            "rules_list",
            "The rules of the session on screen: triggers, aliases, macros, timers and gauges, a line each, with its kind, folder and name.",
            json!({"kind": kind.clone()}),
            &[],
        ),
        tool(
            "rule_get",
            "One rule, as its TOML: what it matches or is bound to, what it does, its folder and tags.",
            json!({"kind": kind.clone(), "name": text("its name"), "folder": folder.clone()}),
            &["kind", "name"],
        ),
        tool(
            "rule_set",
            "Puts one rule in place of the one of its folder and name, or adds it: its TOML as rule_get gives it. Checked first, saved, and run at once.",
            json!({"kind": kind.clone(), "rule": text("the rule's TOML")}),
            &["kind", "rule"],
        ),
        tool(
            "rule_remove",
            "Takes one rule away.",
            json!({"kind": kind, "name": text("its name"), "folder": folder}),
            &["kind", "name"],
        ),
    ]
}

/// What else is of the session on screen, in its profile.
fn of_session() -> Vec<Value> {
    vec![
        tool(
            "scripts_list",
            "The Luau scripts of the session's profile, by their paths inside its scripts folder.",
            json!({}),
            &[],
        ),
        tool(
            "script_get",
            "The code of one script.",
            json!({"path": text("its path, as scripts_list gives it")}),
            &["path"],
        ),
        tool(
            "script_set",
            "Writes a script, new or not, and runs the scripts again. Its code is checked first; one that does not compile is not written.",
            json!({"path": text("a path inside the scripts folder, ending in .luau"), "code": text("its Luau code")}),
            &["path", "code"],
        ),
        tool(
            "variables_list",
            "The player's variables, which their scripts and rules keep. What a plugin lets choose is not among them: plugin_get.",
            json!({}),
            &[],
        ),
        tool(
            "variable_set",
            "Sets a variable to a value, as JSON; null forgets it. Scripts that listen to it are told.",
            json!({"name": text("its name"), "value": {"description": "its value, as JSON"}}),
            &["name", "value"],
        ),
        tool(
            "plugins_list",
            "The plugins there are for the session's profile, and which are on.",
            json!({}),
            &[],
        ),
        tool(
            "plugin_set",
            "Switches a plugin on or off in the session's profile.",
            json!({"name": text("its name, from plugins_list"), "on": {"type": "boolean"}}),
            &["name", "on"],
        ),
        tool(
            "plugin_get",
            "A plugin, and what it lets the player choose: each setting, what it is now, and what it may be. A plugin that is off lets nothing be chosen.",
            json!({"name": text("its name, from plugins_list")}),
            &["name"],
        ),
        tool(
            "plugin_setting_set",
            "Changes what a plugin lets choose, as the player would in its tab: a value it may be, as plugin_get says. The plugin follows it at once.",
            json!({"plugin": text("its name"), "setting": text("the setting's name, from plugin_get"), "value": {"description": "what it is to be, as JSON"}}),
            &["plugin", "setting", "value"],
        ),
        tool(
            "sounds_list",
            "The sound files there are for the session's profile, by the names scripts play them by.",
            json!({}),
            &[],
        ),
        tool(
            "luau_run",
            "Runs Luau in the session, to try what the API does or gives: what it prints is the answer. Not a way to set things up: what is set this way is not kept as a script is.",
            json!({"code": text("Luau code")}),
            &["code"],
        ),
    ]
}

/// The reference of this Muddie, as it was built: what reference_get gives.
pub fn reference(part: &str) -> Option<&'static str> {
    match part {
        "scripting" => Some(include_str!("../../../docs/scripting.md")),
        "types" => Some(include_str!("../../../docs/muddie.d.luau")),
        "plugins" => Some(include_str!("../../../docs/plugins.md")),
        _ => None,
    }
}

/// Where Muddie, while it listens, leaves where and with what key.
pub fn door(config: &Path) -> PathBuf {
    config.join("mcp.json")
}

/// Asks the Muddie that is open to use `tool`, as the door at `door` says
/// where it is: what came of it, or why not.
fn ask(door: &Path, tool: &str, arguments: &Value) -> Result<String, String> {
    let closed = || {
        "Muddie is not open, or does not let an AI change it: open it, and in Settings, General, switch on Let an AI set up Muddie.".to_owned()
    };
    let text = std::fs::read_to_string(door).map_err(|_| closed())?;
    let open: Value = serde_json::from_str(&text).map_err(|_| closed())?;
    let port = open["port"].as_u64().ok_or_else(closed)?;
    let mut stream = TcpStream::connect(("127.0.0.1", port as u16)).map_err(|_| closed())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(70)))
        .map_err(|error| error.to_string())?;
    let asked = json!({"key": open["key"], "tool": tool, "arguments": arguments});
    writeln!(stream, "{asked}").map_err(|error| error.to_string())?;
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .map_err(|error| error.to_string())?;
    let answer: Value = serde_json::from_str(&line).map_err(|_| closed())?;
    let said = answer["text"].as_str().unwrap_or_default().to_owned();
    match answer["ok"].as_bool() {
        Some(true) => Ok(said),
        _ => Err(said),
    }
}

/// The answer to one message of MCP, if it asks for one.
pub fn answer(message: &Value, door: &Path) -> Option<Value> {
    let id = message.get("id")?.clone();
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let version = message["params"]["protocolVersion"]
                .as_str()
                .unwrap_or("2025-06-18");
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "muddie", "version": crate::plugins::version::CURRENT},
                "instructions": "Muddie is an accessible MUD client, much used by blind players. These tools change it while it is open, as its player would: each change is checked as Muddie checks the player's, and said to the player. Read reference_get before writing rules or scripts, and read what there is before changing it.",
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = message["params"]["name"].as_str().unwrap_or_default();
            let arguments = message["params"]["arguments"].clone();
            let (said, wrong) = match ask(door, name, &arguments) {
                Ok(said) => (said, false),
                Err(why) => (why, true),
            };
            json!({"content": [{"type": "text", "text": said}], "isError": wrong})
        }
        other => {
            let error = json!({"code": -32601, "message": format!("no method {other}")});
            return Some(json!({"jsonrpc": "2.0", "id": id, "error": error}));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// `muddie --mcp`: MCP over the standard input and output, one message a
/// line, until the input ends.
pub fn serve() {
    let Some(config) = crate::profile::user_dir(crate::profile::UserDir::Config) else {
        eprintln!("muddie: no configuration folder was found");
        return;
    };
    let door = door(&config);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            return;
        };
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(reply) = answer(&message, &door) {
            let _ = writeln!(stdout, "{reply}");
            let _ = stdout.flush();
        }
    }
}

#[cfg(test)]
mod tests;
