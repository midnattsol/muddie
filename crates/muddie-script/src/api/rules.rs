//! Triggers, aliases, keys and timers, and switching them by their place
//! or their tags.

use super::*;

pub(crate) fn install(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    install_triggers_and_aliases(lua, state)?;
    install_switches(lua, state)?;
    install_macro(lua, state)?;
    install_timers(lua, state)?;
    Ok(())
}

fn install_triggers_and_aliases(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    let globals = lua.globals();
    let add = |name: &str, function: Function| globals.set(name, function);
    for (name, is_alias) in [("trigger", false), ("alias", true)] {
        let shared = Rc::clone(state);
        add(
            name,
            lua.create_function(
                move |_, (pattern, callback, options): (String, Function, Option<Table>)| {
                    let pattern = Pattern::new(&pattern).map_err(mlua::Error::runtime)?;
                    let known = ["place", "tags", "once", "prompt"];
                    only(options.as_ref(), &known[..if is_alias { 3 } else { 4 }])?;
                    let belongs = belongs(options.as_ref())?;
                    let (once, prompt) = match &options {
                        Some(options) => (
                            flag(Some(options), "once")?.unwrap_or(false),
                            flag(Some(options), "prompt")?,
                        ),
                        None => (false, None),
                    };
                    let mut state = shared.borrow_mut();
                    let id = state.next_id();
                    let owner = state.owner.clone();
                    let list = if is_alias {
                        &mut state.aliases
                    } else {
                        &mut state.triggers
                    };
                    list.push(Matcher {
                        id,
                        owner,
                        pattern,
                        callback,
                        belongs,
                        once,
                        prompt,
                    });
                    drop(state);
                    Ok(Made::new(id, &shared))
                },
            )?,
        )?;
    }
    Ok(())
}

/// That `options` give nothing but what is `known`: one misspelt, or of
/// another function, would be left out without a word.
pub(crate) fn only(options: Option<&Table>, known: &[&str]) -> mlua::Result<()> {
    let Some(options) = options else {
        return Ok(());
    };
    for pair in options.pairs::<Value, Value>() {
        let (key, _) = pair?;
        let key = key.to_string().unwrap_or_default();
        if !known.contains(&key.as_str()) {
            return Err(mlua::Error::runtime(format!(
                "there is no option {key} here; there are {}",
                known.join(", ")
            )));
        }
    }
    Ok(())
}

/// That `name`, of what a script names, is one: an empty name is a
/// mistake, not a thing called nothing.
pub(crate) fn named(name: &str, what: &str) -> mlua::Result<()> {
    match name.trim().is_empty() {
        true => Err(mlua::Error::runtime(format!("{what} needs a name"))),
        false => Ok(()),
    }
}

/// What a value is, as the author of a script names it: a whole number
/// is a number too.
pub(crate) fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Integer(_) | Value::Number(_) => "number",
        Value::String(_) => "text",
        Value::Boolean(_) => "true or false",
        other => other.type_name(),
    }
}

/// The option `key` of `options`, which is true or false, or not given:
/// anything else is a mistake, not taken for true.
pub(crate) fn flag(options: Option<&Table>, key: &str) -> mlua::Result<Option<bool>> {
    let Some(options) = options else {
        return Ok(None);
    };
    match options.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::Boolean(on) => Ok(Some(on)),
        other => Err(mlua::Error::runtime(format!(
            "{key} is true or false, not {}",
            crate::api::kind_of(&other)
        ))),
    }
}

/// What `options` say a thing is switched by: its `place`, a folder and
/// a name as `"Folder/Name"`, and its `tags`, a list or one alone.
pub(super) fn belongs(options: Option<&Table>) -> mlua::Result<Belongs> {
    let Some(options) = options else {
        return Ok(Belongs::default());
    };
    let place = options.get::<Option<String>>("place")?;
    let tags = match options.get::<Value>("tags")? {
        Value::Nil => Vec::new(),
        Value::String(tag) => vec![tag.to_string_lossy()],
        Value::Table(tags) => tags
            .sequence_values::<String>()
            .collect::<mlua::Result<_>>()?,
        _ => return Err(mlua::Error::runtime("tags must be a list of names")),
    };
    let place = place
        .map(|place| place.trim().to_owned())
        .filter(|place| !place.is_empty());
    Ok(Belongs { place, tags })
}

/// A table for each kind of thing, to switch one by its place or a folder
/// with all it holds, and one for tags: `enable`, `disable`, `toggle`,
/// `enabled` and `list`.
fn install_switches(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    let globals = lua.globals();
    for kind in Kind::ALL.map(Some).into_iter().chain([None]) {
        let table = lua.create_table()?;
        let shared = Rc::clone(state);
        table.set(
            "enabled",
            lua.create_function(move |_, name: String| {
                let switches = &shared.borrow().switches;
                Ok(match kind {
                    Some(kind) => switches.place_on(kind, &name),
                    None => switches.tag_on(&name),
                })
            })?,
        )?;
        for (verb, wanted) in [
            ("enable", Some(true)),
            ("disable", Some(false)),
            ("toggle", None),
        ] {
            let shared = Rc::clone(state);
            table.set(
                verb,
                lua.create_function(move |_, name: String| {
                    let state = &mut *shared.borrow_mut();
                    state.changed = true;
                    let switches = &mut state.switches;
                    let was = match kind {
                        Some(kind) => switches.place_on(kind, &name),
                        None => switches.tag_on(&name),
                    };
                    let on = wanted.unwrap_or(!was);
                    match kind {
                        Some(kind) => switches.set_place(kind, &name, on),
                        None => switches.set_tag(&name, on),
                    }
                    Ok(on)
                })?,
            )?;
        }
        // All there is: the places of a kind, or the tags, which are the
        // things themselves.
        let shared = Rc::clone(state);
        table.set(
            if kind.is_some() { "places" } else { "all" },
            lua.create_function(move |_, ()| {
                let state = shared.borrow();
                Ok(match kind {
                    Some(kind) => state.place_names(kind),
                    None => state.tag_names(),
                })
            })?,
        )?;
        globals.set(kind.map_or("tags", Kind::table), table)?;
    }
    Ok(())
}

fn install_macro(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    let globals = lua.globals();
    let add = |name: &str, function: Function| globals.set(name, function);
    let shared = Rc::clone(state);
    add(
        "macro",
        lua.create_function(
            move |_, (key, action, options): (String, Value, Option<mlua::Table>)| {
                let action = match action {
                    Value::String(command) => MacroAction::Command(command.to_string_lossy()),
                    Value::Function(function) => MacroAction::Function(function),
                    _ => return Err(mlua::Error::runtime("macro needs a command or a function")),
                };
                only(options.as_ref(), &["place", "tags"])?;
                bindable(&key).map_err(mlua::Error::runtime)?;
                let belongs = belongs(options.as_ref())?;
                let mut state = shared.borrow_mut();
                let id = state.next_id();
                let owner = state.owner.clone();
                let bound = state.macros.entry(key_name(&key)).or_default();
                // A key made a macro again by the same script, under the same
                // name, is replaced; another script's stays, under it.
                bound.retain(|known| known.owner != owner || known.belongs.place != belongs.place);
                bound.push(Macro {
                    id,
                    owner,
                    belongs,
                    action,
                });
                drop(state);
                Ok(Made::new(id, &shared))
            },
        )?,
    )?;
    Ok(())
}

fn install_timers(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    let globals = lua.globals();
    let add = |name: &str, function: Function| globals.set(name, function);
    for (name, repeats) in [("after", false), ("every", true)] {
        let shared = Rc::clone(state);
        add(
            name,
            lua.create_function(
                move |_, (seconds, callback, options): (f64, Function, Option<mlua::Table>)| {
                    only(options.as_ref(), &["place", "tags"])?;
                    let belongs = belongs(options.as_ref())?;
                    let delay = Duration::try_from_secs_f64(seconds)
                        .map_err(|_| mlua::Error::runtime("the time must be a positive number"))?
                        .max(MIN_TIMER_INTERVAL);
                    let due = Instant::now()
                        .checked_add(delay)
                        .ok_or_else(|| mlua::Error::runtime("the time is too large"))?;
                    let mut state = shared.borrow_mut();
                    let id = state.next_id();
                    let owner = state.owner.clone();
                    state.timers.push(Timer {
                        id,
                        owner,
                        belongs,
                        due,
                        period: repeats.then_some(delay),
                        callback,
                    });
                    drop(state);
                    Ok(Made::new(id, &shared))
                },
            )?,
        )?;
    }
    Ok(())
}
