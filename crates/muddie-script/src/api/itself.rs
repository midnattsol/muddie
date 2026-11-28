//! `script`: where the script running is, for it to name its places from
//! its own, as a plugin's are in the plugin's folder, rather than write
//! them out each time. Read as it runs, in what it made too.

use super::*;
use mlua::IntoLua;

/// What there is to read.
const FIELDS: [&str; 3] = ["place", "folder", "plugin"];

pub(super) fn install(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    let itself = lua.create_table()?;
    let meta = lua.create_table()?;
    let shared = Rc::clone(state);
    meta.set(
        "__index",
        lua.create_function(move |lua, (_, field): (Table, String)| {
            let state = shared.borrow();
            let (place, plugin) = place_of(&state);
            let folder = place.rsplit_once('/').map_or("", |(folder, _)| folder);
            match field.as_str() {
                "place" => place.as_str().into_lua(lua),
                "folder" => folder.into_lua(lua),
                "plugin" => plugin.as_deref().into_lua(lua),
                other => Err(mlua::Error::runtime(format!(
                    "there is no script.{other}; there are {}",
                    FIELDS.join(", ")
                ))),
            }
        })?,
    )?;
    meta.set(
        "__newindex",
        lua.create_function(|_, (_, field): (Table, String)| -> mlua::Result<()> {
            Err(mlua::Error::runtime(format!(
                "script.{field} is where the script is, not set"
            )))
        })?,
    )?;
    itself.set_metatable(Some(meta))?;
    lua.globals().set("script", itself)
}

/// Where the script running is, as the frontend told, or else by its
/// file's name; and its plugin, if it is of one.
fn place_of(state: &State) -> (String, Option<String>) {
    if let Some(known) = state.script_places.get(&state.owner) {
        return known.clone();
    }
    let path = std::path::Path::new(&state.owner);
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    (name.into_owned(), None)
}
