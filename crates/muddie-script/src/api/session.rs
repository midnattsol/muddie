//! The session: where it is connected, who reads it, and how commands are
//! typed in it.

use super::*;

/// What there is to ask of the session.
const FIELDS: [&str; 8] = [
    "connected",
    "host",
    "profile",
    "reader",
    "focused",
    "separator",
    "input",
    "game_aloud",
];

pub(crate) fn install(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    let session = super::group(lua, "session")?;
    install_completions(lua, state, &session)?;
    let shared = Rc::clone(state);
    session.set(
        "feed",
        lua.create_function(move |_, text: Text| {
            shared.borrow_mut().actions.push(Action::Feed(text.0));
            Ok(())
        })?,
    )?;
    let meta = lua.create_table()?;
    let shared = Rc::clone(state);
    meta.set(
        "__index",
        lua.create_function(move |lua, (_, field): (Table, String)| {
            let state = shared.borrow();
            Ok(match field.as_str() {
                "connected" => Value::Boolean(state.session.connected),
                "host" => Value::String(lua.create_string(&state.session.host)?),
                "profile" => match &state.session.profile {
                    Some(name) => Value::String(lua.create_string(name)?),
                    None => Value::Nil,
                },
                "reader" => Value::Boolean(state.screen_reader),
                "focused" => Value::Boolean(state.focused.unwrap_or(false)),
                "game_aloud" => Value::Boolean(state.reading()),
                "input" => match &state.input {
                    Some(text) => Value::String(lua.create_string(text)?),
                    None => Value::Nil,
                },
                "separator" => match state.separator.now() {
                    None => Value::String(lua.create_string(";")?),
                    Some(None) => Value::Boolean(false),
                    Some(Some(text)) => Value::String(lua.create_string(text)?),
                },
                other => {
                    return Err(mlua::Error::runtime(format!(
                        "there is no session.{other}; there are {}, feed and completions",
                        FIELDS.join(", ")
                    )));
                }
            })
        })?,
    )?;
    let shared = Rc::clone(state);
    meta.set(
        "__newindex",
        lua.create_function(move |_, (_, field, value): (Table, String, Value)| {
            match field.as_str() {
                "separator" => set_separator(&shared, value),
                "input" => set_input(&shared, &value),
                "game_aloud" => set_reading(&shared, &value),
                _ => Err(mlua::Error::runtime(format!(
                    "session.{field} is asked for, not set"
                ))),
            }
        })?,
    )?;
    session.set_metatable(Some(meta))
}

/// Words for Tab to offer.
fn install_completions(lua: &Lua, state: &Rc<RefCell<State>>, session: &Table) -> mlua::Result<()> {
    let shared = Rc::clone(state);
    session.set(
        "completions",
        lua.create_function(move |_, (name, words): (String, Option<Vec<String>>)| {
            let words = words.unwrap_or_default();
            let state = &mut *shared.borrow_mut();
            // Each script's own; none takes away its own.
            match words.is_empty() {
                true => drop(state.completions.unset(&state.owner, &name)),
                false => state.completions.set(&state.owner, &name, words),
            }
            Ok(())
        })?,
    )
}

/// Puts a text in the command line, unless what is typed there is not to be
/// told.
fn set_input(state: &Rc<RefCell<State>>, text: &Value) -> mlua::Result<()> {
    let text = match text {
        Value::Nil => String::new(),
        Value::String(text) => text.to_str()?.to_owned(),
        _ => return Err(mlua::Error::runtime("session.input is a text")),
    };
    let mut state = state.borrow_mut();
    if state.input.is_some() {
        state.input = Some(text.clone());
        state.actions.push(Action::Input(text));
    }
    Ok(())
}

/// Has the game read aloud, or not: `nil` is read aloud again.
fn set_reading(state: &Rc<RefCell<State>>, value: &Value) -> mlua::Result<()> {
    let reading = match value {
        Value::Nil => None,
        Value::Boolean(reading) => Some(*reading),
        other => {
            return Err(mlua::Error::runtime(format!(
                "session.game_aloud is true or false, not {}",
                crate::api::kind_of(other)
            )));
        }
    };
    // Nil takes away this script's own, and what was before is back.
    let state = &mut *state.borrow_mut();
    let before = state.reading();
    match reading {
        Some(reading) => state.game_aloud.set(&state.owner, reading),
        None => drop(state.game_aloud.unset(&state.owner)),
    }
    if state.reading() != before {
        state.actions.push(Action::Reading(state.reading()));
    }
    Ok(())
}

/// Sets what separates the commands typed on one line: a text; `false`, for
/// none; nothing, for `;` again.
fn set_separator(state: &Rc<RefCell<State>>, separator: Value) -> mlua::Result<()> {
    let state = &mut *state.borrow_mut();
    let owner = state.owner.clone();
    match separator {
        Value::Nil => drop(state.separator.unset(&owner)),
        Value::Boolean(false) => state.separator.set(&owner, None),
        Value::String(text) => state.separator.set(&owner, Some(text.to_str()?.to_owned())),
        other => {
            return Err(mlua::Error::runtime(format!(
                "session.separator is a text, or false for none, not {}",
                crate::api::kind_of(&other)
            )));
        }
    }
    Ok(())
}
