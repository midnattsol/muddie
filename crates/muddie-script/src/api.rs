//! The functions scripts are given, by what they are for.

use super::*;

pub(crate) use aloud::{AfterText, aloud_of};
pub use keys::{CheckKeys, KnownShortcut};
pub(crate) use language::{Told, texts_of};
pub use language::{in_interface_language, set_interface_language};
pub(crate) use rules::{flag, kind_of, named, only};
#[cfg(test)]
pub(crate) use screen::GAUGE;
pub(crate) use wait::Stopped;

mod aloud;
mod choosing;
mod data;
mod itself;
mod keys;
mod language;
mod memory;
mod output;
mod require;
mod rules;
mod screen;
mod session;
mod sound;
mod wait;

/// Defines the global functions scripts call.
pub(crate) fn install_api(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<Stopped> {
    // Which Muddie, and which API: what it gives is never taken away
    // within the same API.
    let muddie = lua.create_table()?;
    muddie.set("api", crate::API)?;
    muddie.set("version", env!("CARGO_PKG_VERSION"))?;
    muddie.set_readonly(true);
    lua.globals().set("muddie", muddie)?;
    output::install(lua, state)?;
    itself::install(lua, state)?;
    crate::settings::install(lua, state)?;
    language::install(lua)?;
    rules::install(lua, state)?;
    memory::install(lua, state)?;
    sound::install(lua, state)?;
    require::install(lua, state)?;
    data::install(lua, state)?;
    screen::install(lua, state)?;
    session::install(lua, state)?;
    keys::install(lua, state)?;
    choosing::install(lua, state)?;
    wait::install(lua, state)
}

/// The global table of that name, made if there is none: what there is to
/// do with one kind of thing.
fn group(lua: &Lua, name: &str) -> mlua::Result<Table> {
    let globals = lua.globals();
    if let Some(table) = globals.get::<Option<Table>>(name)? {
        return Ok(table);
    }
    let table = lua.create_table()?;
    globals.set(name, &table)?;
    Ok(table)
}
