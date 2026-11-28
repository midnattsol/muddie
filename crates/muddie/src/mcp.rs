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

/// What an AI can do, with what each needs, as MCP lists them.
pub fn tools() -> Value {
    let none = json!({"type": "object", "properties": {}});
    let tool = |name: &str, about: &str, input: Value| json!({"name": name, "description": about, "inputSchema": input});
    let text = |about: &str| json!({"type": "string", "description": about});
    json!([
        tool(
            "settings_get",
            "Muddie's settings, as TOML: theme, language, speech, sounds, and the rest.",
            none.clone()
        ),
        tool(
            "settings_set",
            "Changes some settings: a TOML of only the keys to change, as settings_get writes them. Checked as Muddie reads them; nothing changes if one is wrong.",
            json!({"type": "object", "properties": {"changes": text("TOML with the keys to change")}, "required": ["changes"]})
        ),
        tool(
            "shortcuts_get",
            "Every shortcut: its name, where it works, what it does and its keys.",
            none.clone()
        ),
        tool(
            "shortcut_set",
            "Gives a shortcut other keys, as \"ctrl+shift+p\" or \"numpad8\"; none to leave it with none. Keys it cannot have are refused, with why.",
            json!({"type": "object", "properties": {"name": text("the shortcut's name, from shortcuts_get"), "keys": {"type": "array", "items": {"type": "string"}}}, "required": ["name", "keys"]})
        ),
        tool(
            "rules_get",
            "The rules of the session on screen, as its rules.toml: triggers, aliases, macros, timers, gauges and folders.",
            none.clone()
        ),
        tool(
            "rules_set",
            "Puts these rules, the whole rules.toml as rules_get gives it, in place of the session's: checked first, saved and run at once.",
            json!({"type": "object", "properties": {"rules": text("the whole rules.toml")}, "required": ["rules"]})
        ),
        tool(
            "scripts_list",
            "The Luau scripts of the session's profile, by their paths inside its scripts folder.",
            none.clone()
        ),
        tool(
            "script_read",
            "The code of one of those scripts.",
            json!({"type": "object", "properties": {"path": text("its path, as scripts_list gives it")}, "required": ["path"]})
        ),
        tool(
            "script_write",
            "Writes a script, new or not, and runs the scripts again. Its code is checked first; one that does not compile is not written. The API is in https://github.com/midnattsol/muddie/blob/main/docs/scripting.md",
            json!({"type": "object", "properties": {"path": text("a path inside the scripts folder, ending in .luau"), "code": text("its Luau code")}, "required": ["path", "code"]})
        ),
        tool(
            "plugins_list",
            "The plugins there are for the session's profile, and which are on.",
            none.clone()
        ),
        tool(
            "plugin_switch",
            "Switches a plugin on or off in the session's profile.",
            json!({"type": "object", "properties": {"name": text("its name, from plugins_list"), "on": {"type": "boolean"}}, "required": ["name", "on"]})
        ),
    ])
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
        .set_read_timeout(Some(Duration::from_secs(30)))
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
                "instructions": "Muddie is a MUD client. These tools change it while it is open, as its player would; each change is said to the player.",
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
