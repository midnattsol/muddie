//! Saying more of a mistake than Luau does: of a call to what there is not,
//! which it says is of a nil value, what was called.

use super::*;

/// Where the code of what is run is kept, to be looked at.
#[derive(Default)]
pub(super) struct Sources(HashMap<(String, String), String>);

impl Sources {
    /// Keeps the code that `owner` runs, told in its mistakes as `name`.
    pub(super) fn keep(&mut self, owner: &str, name: &str, code: &str) {
        (self.0).insert((owner.to_owned(), name.to_owned()), code.to_owned());
    }

    pub(super) fn forget(&mut self, owner: &str) {
        self.0.retain(|(known, _), _| known != owner);
    }

    fn line(&self, owner: &str, name: &str, line: usize) -> Option<&str> {
        let code = |owner: &str| self.0.get(&(owner.to_owned(), name.to_owned()));
        // A module is of no script.
        (code(owner).or_else(|| code("")))?
            .lines()
            .nth(line.checked_sub(1)?)
    }
}

/// What Luau says of a call to nothing.
const NIL_CALL: &str = "attempt to call a nil value";

impl Engine {
    /// A mistake, with what was called if it was a call to what there is not.
    pub(super) fn explain(&self, message: String) -> String {
        self.called_nothing(&message).unwrap_or(message)
    }

    fn called_nothing(&self, message: &str) -> Option<String> {
        let place = message
            .strip_suffix(NIL_CALL)?
            .trim_end()
            .strip_suffix(':')?;
        let (name, line) = place.rsplit_once(':')?;
        let state = self.state.borrow();
        let code = state.sources.line(&state.owner, name, line.parse().ok()?)?;
        let calls = calls_in(code);
        drop(state);
        let mut nothing: Vec<&String> =
            (calls.iter()).filter(|call| !self.is_there(call)).collect();
        nothing.dedup();
        match nothing.as_slice() {
            [call] => Some(format!("{place}: there is no function {call}")),
            _ => None,
        }
    }

    /// Whether there is something of this name, or path of names.
    fn is_there(&self, path: &str) -> bool {
        let mut value = Value::Table(self.lua.globals());
        for name in path.split(['.', ':']) {
            value = match value {
                Value::Table(table) => table.get(name).unwrap_or(Value::Nil),
                Value::String(_) => return true,
                _ => return false,
            };
        }
        !value.is_nil()
    }
}

/// What a line of Luau calls, by name or path: `send`, `gauges.set`.
fn calls_in(line: &str) -> Vec<String> {
    const WORDS: [&str; 9] = [
        "and", "or", "not", "if", "elseif", "while", "until", "return", "in",
    ];
    let code = without_texts(line);
    let is_name = |ch: char| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == ':';
    let mut calls = Vec::new();
    for (at, _) in code.match_indices(['(', '"', '{']) {
        let before = code[..at].trim_end();
        let start = before.rfind(|ch| !is_name(ch)).map_or(0, |at| at + 1);
        let name = &before[start..];
        let defined = before[..start].trim_end().ends_with("function");
        let plain = name.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_');
        if plain && !defined && !WORDS.contains(&name) && name != "function" {
            calls.push(name.to_owned());
        }
    }
    calls
}

/// A line of Luau with nothing in its texts, and without its comment.
fn without_texts(line: &str) -> String {
    let mut code = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '-' if chars.peek() == Some(&'-') => break,
            '"' | '\'' | '`' => {
                code.push('"');
                while let Some(inside) = chars.next() {
                    match inside {
                        '\\' => drop(chars.next()),
                        inside if inside == ch => break,
                        _ => {}
                    }
                }
                code.push(')');
            }
            ch => code.push(ch),
        }
    }
    code
}

impl Engine {
    /// A mistake as the author of a script reads it: where in the script,
    /// what of Muddie's it called, and what was wrong, in plain words; and
    /// what was called if it was a call to what there is not.
    pub(super) fn told(&self, error: &mlua::Error) -> String {
        self.explain(self.placed(error).unwrap_or_else(|| describe(error)))
    }

    /// A mistake in a function of Muddie's, said where it was called from.
    fn placed(&self, error: &mlua::Error) -> Option<String> {
        let mlua::Error::CallbackError { traceback, cause } = error else {
            return None;
        };
        // One called from a function of the script's called by Muddie's: the
        // innermost is where it went wrong.
        if let Some(inner) = self.placed(cause) {
            return Some(inner);
        }
        let (short, file, line) = called_from(traceback)?;
        Some(match self.full_name(&file, line, &short) {
            name if name.is_empty() => format!("{file}:{line}: {}", plain(cause)),
            name => format!("{file}:{line}: {name}: {}", plain(cause)),
        })
    }

    /// The whole name of what the line called by its last part, as
    /// `gauges.set` for `set`: as Luau tells it only by that.
    /// Without its name, the first call of the line to what there is.
    fn full_name(&self, file: &str, line: usize, short: &str) -> String {
        let calls = {
            let state = self.state.borrow();
            calls_in(
                state
                    .sources
                    .line(&state.owner, file, line)
                    .unwrap_or_default(),
            )
        };
        // Unnamed, it is the one call of the line to what there is, if it
        // has but one: else it is not guessed at.
        if short.is_empty() {
            let there: Vec<&String> = calls.iter().filter(|call| self.is_there(call)).collect();
            return match there.as_slice() {
                [one] => (*one).clone(),
                _ => String::new(),
            };
        }
        let named = |call: &String| {
            call == short
                || call.ends_with(&format!(".{short}"))
                || call.ends_with(&format!(":{short}"))
        };
        (calls.iter().find(|call| named(call)).cloned()).unwrap_or_else(|| short.to_owned())
    }
}

/// From Luau's traceback, the function of Muddie's that failed and the
/// script and line it was called from.
fn called_from(traceback: &str) -> Option<(String, String, usize)> {
    let mut lines = traceback.lines().map(str::trim);
    // Its name, or none if Luau does not know it: `[C]: in ?`.
    let short = lines.by_ref().find_map(|line| {
        let called = line.strip_prefix("[C]: in ")?;
        Some(
            called
                .strip_prefix("function '")
                .and_then(|name| name.strip_suffix('\''))
                .unwrap_or_default(),
        )
    })?;
    let short = short.to_owned();
    // `name:12: in ...`, as scripts are named, or `[string "name"]:12:`.
    let place = lines.next()?;
    let (file, rest) = match place.strip_prefix("[string \"") {
        Some(named) => named.split_once("\"]:")?,
        None => {
            let at = (place.match_indices(':'))
                .find(|(at, _)| {
                    place[at + 1..]
                        .split(':')
                        .next()
                        .is_some_and(|line| line.parse::<usize>().is_ok())
                })?
                .0;
            (&place[..at], &place[at + 1..])
        }
    };
    let line = rest.split(':').next()?.parse().ok()?;
    Some((short, file.to_owned(), line))
}

/// What was wrong, in the words a script's author uses.
fn plain(error: &mlua::Error) -> String {
    match error {
        mlua::Error::CallbackError { cause, .. } => plain(cause),
        mlua::Error::BadArgument { pos, cause, .. } => format!("argument {pos}: {}", plain(cause)),
        mlua::Error::FromLuaConversionError { from, to, message } => {
            let more = message
                .as_deref()
                .filter(|more| !more.starts_with("expected"));
            match more {
                Some(more) => format!("{}, not {} ({more})", wanted(to), given(from)),
                None => format!("{}, not {}", wanted(to), given(from)),
            }
        }
        mlua::Error::RuntimeError(message) => message
            .split("\nstack traceback:")
            .next()
            .unwrap_or_default()
            .to_owned(),
        other => other.to_string(),
    }
}

/// What a value had to be, as Rust names its type.
fn wanted(to: &str) -> String {
    let said = match to {
        "String" | "BString" | "StdString" | "string" => "text",
        "f64" | "f32" | "number" | "Number" => "a number",
        "i8" | "i16" | "i32" | "i64" | "isize" | "integer" | "Integer" => "a whole number",
        "u8" | "u16" | "u32" | "u64" | "usize" => "a whole number, zero or more",
        "bool" | "boolean" => "true or false",
        "table" | "Table" => "a table",
        "function" | "Function" => "a function",
        other => return format!("expected {other}"),
    };
    format!("expected {said}")
}

/// What was given, as Luau names its type.
fn given(from: &str) -> &str {
    match from {
        "nil" => "nil",
        "integer" | "number" => "a number",
        "string" => "text",
        "boolean" => "true or false",
        "table" => "a table",
        "function" => "a function",
        other => other,
    }
}
