//! Muddie set up by an AI, over the Model Context Protocol: `muddie --mcp`
//! is the server an AI's client starts, and it speaks MCP over its standard
//! input and output; what it is asked it passes on to the Muddie that is
//! open, which does it as if the player had, and says so. Muddie listens
//! only on this computer, only while switched on in its settings, and only
//! to who has the key it leaves in the user's configuration folder.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

pub mod listen;

/// What an AI can do, with what each needs, as MCP lists them. One way to
/// do each thing, named alike: `things_list`, `thing_get`, `thing_set`,
/// `thing_remove`.
pub fn tools() -> Value {
    Value::Array(
        [
            of_muddie(),
            in_session(of_rules()),
            in_session(of_session()),
        ]
        .concat(),
    )
}

/// Tools of a session, each told which by its profile, or the one on
/// screen: a session switched to while it was asked is not the one used.
fn in_session(mut tools: Vec<Value>) -> Vec<Value> {
    let profile = text(
        "the profile of the session to use, as profiles_list names it; none for the session on screen",
    );
    for tool in &mut tools {
        tool["inputSchema"]["properties"]["profile"] = profile.clone();
    }
    tools
}

/// A tool as MCP lists it: what it only reads, and what takes away.
fn tool(name: &str, about: &str, mut properties: Value, required: &[&str]) -> Value {
    // A list may be long: it is given a page at a time.
    if name.ends_with("_list") {
        let from = json!({"type": "integer", "description": format!("the line to start from, 1 the first; a page is {PAGE} lines, or 48 KB")});
        properties["from"] = from;
    }
    let input = json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    });
    let reads = name.ends_with("_list") || name.ends_with("_get");
    let annotations = json!({
        "readOnlyHint": reads,
        // What changes may change what was there: only reading is not.
        "destructiveHint": !reads,
        "openWorldHint": name == "luau_run",
    });
    json!({"name": name, "description": about, "inputSchema": input, "annotations": annotations})
}

/// Whether what `tool` is given is as its schema says: every key it needs,
/// none it does not know, each of its kind. Checked where it is asked and
/// where it is done, as one that has the key may ask without asking here.
pub fn check(tool: &str, arguments: &Value) -> Result<(), String> {
    let all = tools();
    let Some(schema) = (all.as_array().into_iter().flatten()).find(|one| one["name"] == tool)
    else {
        return Err(format!("There is no tool {tool}."));
    };
    let schema = &schema["inputSchema"];
    let empty = serde_json::Map::new();
    let given = match arguments {
        Value::Null => &empty,
        Value::Object(given) => given,
        _ => return Err(format!("{tool} is given an object of its arguments.")),
    };
    for needed in schema["required"].as_array().into_iter().flatten() {
        let needed = needed.as_str().unwrap_or_default();
        if !given.contains_key(needed) {
            return Err(format!("{tool} needs {needed}."));
        }
    }
    for (key, value) in given {
        let Some(kind) = schema["properties"].get(key) else {
            return Err(format!("{tool} has no argument {key}."));
        };
        if !of_kind(kind, value) {
            let wanted = kind["type"].as_str().unwrap_or("JSON");
            return Err(match kind["enum"].as_array() {
                Some(one_of) => {
                    format!("{tool}: {key} is one of {}.", Value::Array(one_of.clone()))
                }
                None if wanted == "integer" => format!("{tool}: {key} is an integer >= 1."),
                None => format!("{tool}: {key} is a {wanted}."),
            });
        }
    }
    Ok(())
}

/// Whether `value` is of the kind `kind` says: any, if it says none.
fn of_kind(kind: &Value, value: &Value) -> bool {
    let fits = match kind["type"].as_str() {
        Some("string") => value.is_string(),
        Some("boolean") => value.is_boolean(),
        Some("integer") => value.as_u64().is_some_and(|number| number >= 1),
        Some("array") => (value.as_array())
            .is_some_and(|items| items.iter().all(|item| of_kind(&kind["items"], item))),
        _ => true,
    };
    fits && kind["enum"]
        .as_array()
        .is_none_or(|one_of| one_of.contains(value))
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
            "The reference of this Muddie, as it is installed, in the player's language if it is written in it: scripting, the whole Luau API; types, its definitions; plugins, how to make one. Read it before writing rules or scripts.",
            json!({"part": {"type": "string", "enum": ["scripting", "types", "plugins"], "description": "which part"}, "from": {"type": "integer", "description": "the line to start from, 1 the first; a page is 800 lines, or 48 KB"}}),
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
            "Every shortcut: its name, where it works, what it does and the keys it has now; where a script gave it others, those chosen under them; where they are not its own, its own, to put back with shortcut_set.",
            json!({}),
            &[],
        ),
        tool(
            "shortcut_set",
            "Gives a shortcut other keys, as \"ctrl+shift+p\" or \"numpad8\"; none to leave it with none. Keys it cannot have are refused, with why.",
            json!({"name": text("its name, from shortcuts_list"), "keys": {"type": "array", "items": {"type": "string"}, "description": "every key it is to have; [] for none"}}),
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
    let kind = json!({"type": "string", "enum": ["trigger", "alias", "macro", "timer", "gauge"], "description": "the kind of rule"});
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
            "The Luau scripts of the session's profile, by their paths inside its scripts folder; then the files of the plugins made in this Muddie, as plugins/Name/file.",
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
            "Writes a script, new or not, and runs the scripts again. Its code is checked first; one that does not compile is not written. Under plugins/Name/ it writes a plugin made in this Muddie, if the player lets the AI write plugins: its plugin.toml, rules.toml, scripts, and modules in lib/, each checked as Muddie checks a plugin's; never one installed. A plugin is switched on with plugin_set.",
            json!({"path": text("a path inside the scripts folder, ending in .luau; or plugins/Name/file"), "code": text("its Luau code, or the TOML of plugin.toml or rules.toml")}),
            &["path", "code"],
        ),
        tool(
            "script_remove",
            "Takes a script away, and runs the scripts again: what they kept only in memory, not in variables, starts afresh. Never one of a plugin installed. Under plugins/Name/ it takes away a file of a plugin made in this Muddie, if the player lets the AI write plugins; its plugin.toml takes away the whole plugin.",
            json!({"path": text("its path, as scripts_list gives it")}),
            &["path"],
        ),
        tool(
            "output_get",
            "The last lines of the session's output, as they are on screen: what the game sent, and what Muddie and the scripts said. To write triggers that match what really comes.",
            json!({"lines": {"type": "integer", "description": "how many of the last lines; 100 if none, 1000 at most"}}),
            &[],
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
            json!({"name": text("its name"), "value": {"description": "its value, as JSON; null forgets it"}}),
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
            json!({"name": text("its name, from plugins_list"), "on": {"type": "boolean", "description": "true to switch it on"}}),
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
            json!({"name": text("its name, from plugins_list"), "setting": text("the setting's name, from plugin_get"), "value": {"description": "what it is to be, as JSON; null for what the plugin gives"}}),
            &["name", "setting", "value"],
        ),
        tool(
            "sounds_list",
            "The sound files there are for the session's profile, by the names scripts play them by.",
            json!({}),
            &[],
        ),
        tool(
            "luau_run",
            "Runs Luau in the session, as a script: what it prints is the answer. It can do all a script does, sending to the game too, and what it sets that is kept, as variables, is kept; triggers and the like it makes go when the scripts run again. To set things up for good, write a script with script_set.",
            json!({"code": text("Luau code")}),
            &["code"],
        ),
    ]
}

/// How many lines of a list are given at once.
pub const PAGE: usize = 200;

/// How much a page may weigh, in bytes, however few its lines.
pub const MOST_BYTES: usize = 48 * 1024;

/// The page of `listed` that starts at the line `from`, of `lines` lines
/// at most and no more than [`MOST_BYTES`]; a line longer than that cut,
/// said; and where the next starts, if there is more.
pub fn page(listed: &str, from: Option<u64>, lines: usize) -> String {
    let all: Vec<&str> = listed.lines().collect();
    let start = (from.unwrap_or(1) as usize).saturating_sub(1);
    if start == 0 && all.len() <= lines && listed.len() <= MOST_BYTES {
        return listed.to_owned();
    }
    if start >= all.len() {
        return format!("(There are {} lines: none from {}.)", all.len(), start + 1);
    }
    let (mut shown, mut weight) = (Vec::new(), 0);
    for line in all.iter().skip(start).take(lines) {
        if !shown.is_empty() && weight + line.len() > MOST_BYTES {
            break;
        }
        let mut cut = (*line).to_owned();
        if cut.len() > MOST_BYTES {
            let mut end = MOST_BYTES;
            while !cut.is_char_boundary(end) {
                end -= 1;
            }
            cut.truncate(end);
            cut += &format!(
                " (cut here: the line goes on for {} bytes more)",
                line.len() - end
            );
        }
        weight += cut.len() + 1;
        shown.push(cut);
    }
    let next = start + shown.len();
    let mut paged = shown.join("\n");
    paged += &match next < all.len() {
        true => format!(
            "\n(Lines {} to {next} of {}: the rest from {}.)",
            start + 1,
            all.len(),
            next + 1
        ),
        false => format!("\n(Lines {} to {} of {}.)", start + 1, all.len(), all.len()),
    };
    paged
}

/// The reference of this Muddie, as it was built: what reference_get gives,
/// in the interface's language where there is one in it.
pub fn reference(part: &str) -> Option<&'static str> {
    let languages = [
        ("en".to_owned(), "en".to_owned()),
        ("es".to_owned(), "es".to_owned()),
    ];
    let spanish = muddie_script::in_interface_language(&languages).is_some_and(|code| code == "es");
    match (part, spanish) {
        ("scripting", false) => Some(include_str!("../../../docs/scripting.md")),
        ("scripting", true) => Some(include_str!("../../../docs/scripting.es.md")),
        ("plugins", false) => Some(include_str!("../../../docs/plugins.md")),
        ("plugins", true) => Some(include_str!("../../../docs/plugins.es.md")),
        ("types", _) => Some(include_str!("../../../docs/muddie.d.luau")),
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
        "Muddie is not open, or does not let an AI change it: open it, and in Settings, AI, switch on Let an AI set up Muddie.".to_owned()
    };
    let text = std::fs::read_to_string(door).map_err(|_| closed())?;
    let open: Value = serde_json::from_str(&text).map_err(|_| closed())?;
    let port = (open["port"].as_u64())
        .and_then(|port| u16::try_from(port).ok())
        .ok_or_else(closed)?;
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream =
        TcpStream::connect_timeout(&at, Duration::from_secs(5)).map_err(|_| closed())?;
    (stream.set_read_timeout(Some(Duration::from_secs(70))))
        .and_then(|()| stream.set_write_timeout(Some(Duration::from_secs(10))))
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

/// What the AI is told of Muddie as it starts, before any tool.
const INSTRUCTIONS: &str = "Muddie is an accessible MUD client, much used by blind players. These tools change it while it is open, as its player would: each change is checked as Muddie checks the player's, and said to the player.

- Read reference_get before writing rules, scripts or plugins: scripting for the API, types for its definitions, plugins for how one is made.
- Read what there is before changing it, and tell the player what you changed.
- Change Muddie's files only through these tools, never on disk: a change made beside Muddie is not checked, nor run, nor said.
- Before writing a trigger, read output_get to see the lines as they really come.
- Never put a password in a script, a rule, a variable or a plugin.toml: a profile's password is kept by the system, and Muddie sends it.
- What a tool of a session does is done in the session on screen, or in that of the profile named; each answer says whose.
- A plugin made here is written with script_set under plugins/Name/, if the player lets the AI write plugins, and switched on with plugin_set.";

/// The answer to one message of MCP, if it asks for one.
pub fn answer(message: &Value, door: &Path) -> Option<Value> {
    let id = message.get("id")?.clone();
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => {
            // The version the client asks for, if it is one known here;
            // else the newest known, for the client to say if it can.
            let asked = message["params"]["protocolVersion"].as_str();
            let version = (asked.filter(|asked| VERSIONS.contains(asked))).unwrap_or(VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "muddie", "version": crate::plugins::version::CURRENT},
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = message["params"]["name"].as_str().unwrap_or_default();
            let arguments = message["params"]["arguments"].clone();
            if let Err(why) = check(name, &arguments) {
                let error = json!({"code": -32602, "message": why});
                return Some(json!({"jsonrpc": "2.0", "id": id, "error": error}));
            }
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
    let mut stdin = std::io::stdin().lock();
    let mut stdout = std::io::stdout();
    while let Some(line) = next_line(&mut stdin) {
        let reply = match line.map(|line| serde_json::from_str::<Value>(&line)) {
            Some(Ok(message)) => answer(&message, &door),
            // What cannot be read is answered as JSON-RPC says, with no id.
            _ => {
                let error = json!({"code": -32700, "message": "not JSON, or too long"});
                Some(json!({"jsonrpc": "2.0", "id": null, "error": error}))
            }
        };
        if let Some(reply) = reply {
            let _ = writeln!(stdout, "{reply}");
            let _ = stdout.flush();
        }
    }
}

/// The versions of MCP known here, the newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// How long a line may be: as long as Muddie takes one.
const LONGEST: usize = 4 * 1024 * 1024;

/// The next line said, until the input ends: the line, or none if it was
/// longer than [`LONGEST`] or not text, the rest of it passed over.
fn next_line(input: &mut impl BufRead) -> Option<Option<String>> {
    let mut line = Vec::new();
    let read = (&mut *input)
        .take(LONGEST as u64 + 1)
        .read_until(b'\n', &mut line)
        .ok()?;
    if read == 0 {
        return None;
    }
    if line.len() > LONGEST && line.last() != Some(&b'\n') {
        let mut rest = Vec::new();
        while input.read_until(b'\n', &mut rest).ok()? > 0 && rest.last() != Some(&b'\n') {
            rest.clear();
        }
        return Some(None);
    }
    Some(String::from_utf8(line).ok())
}

#[cfg(test)]
mod tests;
