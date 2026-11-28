//! What a script sets of the map, as fields of `map`: for as long as it is
//! loaded.

use super::*;
use crate::layers::Layers;
use mlua::IntoLua;

/// What there is to set.
const FIELDS: [&str; 6] = [
    "native",
    "persist",
    "learn",
    "language",
    "direction_words",
    "names",
];

/// What scripts set of the map, each its own: the last to set a field has
/// its way, and setting it to nil takes away its own.
#[derive(Default)]
pub(crate) struct MapSettings {
    pub(crate) native: Layers<bool>,
    pub(crate) persist: Layers<bool>,
    pub(crate) learn: Layers<bool>,
    pub(crate) language: Layers<String>,
    pub(crate) directions: Layers<Vec<(String, Vec<String>)>>,
    pub(crate) names: Layers<Naming>,
}

impl MapSettings {
    /// Takes away all `owner` set, and puts to work what is now.
    pub(crate) fn unset(&mut self, owner: &str, map: &mut Map, actions: &mut Vec<Action>) {
        for field in FIELDS {
            self.unset_field(field, owner, map, actions);
        }
    }

    /// Takes away what `owner` set of `field`, and puts to work what is
    /// now: on the map, and what the frontend is to be told.
    fn unset_field(&mut self, field: &str, owner: &str, map: &mut Map, actions: &mut Vec<Action>) {
        match field {
            "native" => drop(self.native.unset(owner)),
            "persist" => {
                if self.persist.unset(owner) && self.persist.now() == Some(&false) {
                    map.stop_storing();
                }
            }
            "learn" => {
                if self.learn.unset(owner) {
                    map.set_learning(self.learn.now().copied().unwrap_or(false));
                }
            }
            "language" => {
                if self.language.unset(owner) {
                    actions.push(Action::Language(
                        self.language.now().cloned().unwrap_or_default(),
                    ));
                }
            }
            "direction_words" => {
                if self.directions.unset(owner) {
                    map.forget_taught_directions();
                    map.teach_directions(self.directions.now().map_or(&[][..], Vec::as_slice));
                }
            }
            _ => {
                if self.names.unset(owner) {
                    map.set_naming(self.names.now().cloned().unwrap_or_default());
                }
            }
        }
    }
}

pub(super) fn install_settings(
    lua: &Lua,
    state: &Rc<RefCell<State>>,
    map: &Rc<RefCell<Map>>,
    api: &Table,
) -> mlua::Result<()> {
    let meta = lua.create_table()?;
    let shared = Rc::clone(state);
    meta.set(
        "__index",
        lua.create_function(move |lua, (_, field): (Table, String)| {
            get(lua, &shared.borrow(), &field)
        })?,
    )?;
    let (shared, world) = (Rc::clone(state), Rc::clone(map));
    meta.set(
        "__newindex",
        lua.create_function(move |_, (_, field, value): (Table, String, Value)| {
            set(&shared, &world, &field, value)
        })?,
    )?;
    api.set_metatable(Some(meta))
}

fn get(lua: &Lua, state: &State, field: &str) -> mlua::Result<Value> {
    let settings = &state.map_settings;
    match field {
        "native" => Ok(Value::Boolean(
            settings.native.now().copied().unwrap_or(true),
        )),
        "persist" => Ok(Value::Boolean(
            settings.persist.now().copied().unwrap_or(true),
        )),
        "learn" => Ok(Value::Boolean(
            settings.learn.now().copied().unwrap_or(false),
        )),
        "language" => settings.language.now().map(String::as_str).into_lua(lua),
        "direction_words" => {
            let directions = lua.create_table()?;
            for (direction, words) in settings.directions.now().into_iter().flatten() {
                directions.set(direction.as_str(), words.clone())?;
            }
            directions.into_lua(lua)
        }
        "names" => {
            let names = lua.create_table()?;
            let naming = settings.names.now().cloned().unwrap_or_default();
            names.set("region", naming.region_before.as_deref())?;
            let exits = naming.exits_between.as_ref();
            names.set("exits", exits.map(|(open, close)| format!("{open}{close}")))?;
            names.into_lua(lua)
        }
        other => Err(mlua::Error::runtime(format!("there is no map.{other}"))),
    }
}

fn set(
    state: &Rc<RefCell<State>>,
    map: &Rc<RefCell<Map>>,
    field: &str,
    value: Value,
) -> mlua::Result<()> {
    let owner = state.borrow().owner.clone();
    let state = &mut *state.borrow_mut();
    let settings = &mut state.map_settings;
    let mut map = map.borrow_mut();
    // Nil takes away what this script set, and what another set is back.
    if value.is_nil() && FIELDS.contains(&field) {
        settings.unset_field(field, &owner, &mut map, &mut state.actions);
        return Ok(());
    }
    match field {
        "native" => settings.native.set(&owner, switch(field, &value)?),
        "persist" => {
            let on = switch(field, &value)?;
            settings.persist.set(&owner, on);
            if !on {
                map.stop_storing();
            }
        }
        "learn" => {
            let on = switch(field, &value)?;
            settings.learn.set(&owner, on);
            map.set_learning(on);
        }
        "language" => {
            let Value::String(text) = value else {
                return Err(mlua::Error::runtime("map.language is a text, as \"es\""));
            };
            let language = text.to_str()?.to_owned();
            settings.language.set(&owner, language.clone());
            state.actions.push(Action::Language(language));
        }
        "direction_words" => {
            let directions = directions_of(table(field, value)?)?;
            map.forget_taught_directions();
            map.teach_directions(&directions);
            settings.directions.set(&owner, directions);
        }
        "names" => {
            let naming = naming_of(table(field, value)?)?;
            map.set_naming(naming.clone());
            settings.names.set(&owner, naming);
        }
        other => {
            return Err(mlua::Error::runtime(format!(
                "there is no map.{other} to set; there are {}",
                FIELDS.join(", ")
            )));
        }
    }
    Ok(())
}

/// Whether something is switched on.
fn switch(field: &str, value: &Value) -> mlua::Result<bool> {
    match value {
        Value::Boolean(on) => Ok(*on),
        _ => Err(mlua::Error::runtime(format!(
            "map.{field} is true or false"
        ))),
    }
}

/// The table a field is set to, or nothing, to put it back.
fn table(field: &str, value: Value) -> mlua::Result<Option<Table>> {
    match value {
        Value::Nil => Ok(None),
        Value::Table(table) => Ok(Some(table)),
        _ => Err(mlua::Error::runtime(format!("map.{field} is a table"))),
    }
}

/// Words for directions: each with one, or a list of them.
fn directions_of(words: Option<Table>) -> mlua::Result<Vec<(String, Vec<String>)>> {
    let mut taught = Vec::new();
    let Some(words) = words else {
        return Ok(taught);
    };
    for pair in words.pairs::<String, Value>() {
        let (direction, said) = pair?;
        let said: Vec<String> = match said {
            Value::String(word) => vec![word.to_str()?.to_owned()],
            Value::Table(list) => list.sequence_values().collect::<mlua::Result<_>>()?,
            other => {
                return Err(mlua::Error::runtime(format!(
                    "the words for {direction} must be a string or a list, not {}",
                    crate::api::kind_of(&other)
                )));
            }
        };
        taught.push((direction, said));
    }
    Ok(taught)
}

/// How the MUD writes the names of rooms.
fn naming_of(ways: Option<Table>) -> mlua::Result<Naming> {
    only(ways.as_ref(), &["region", "exits"])?;
    let Some(ways) = ways else {
        return Ok(Naming::default());
    };
    let exits: Option<String> = ways.get("exits")?;
    let pair: Option<Vec<char>> = exits.map(|pair| pair.chars().collect());
    let exits_between = match pair.as_deref() {
        None => None,
        Some([open, close]) => Some((open.to_string(), close.to_string())),
        Some(_) => {
            return Err(mlua::Error::runtime(
                "exits must be the two characters the exits are written between, such as \"[]\"",
            ));
        }
    };
    Ok(Naming {
        region_before: ways.get("region")?,
        exits_between,
    })
}
