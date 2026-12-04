//! Playing sounds.

use super::*;
use mlua::{UserData, UserDataMethods};

/// A sound a script played, to stop it.
struct Sound {
    id: u64,
    state: Rc<RefCell<State>>,
}

impl UserData for Sound {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("stop", |_, sound, ()| {
            let mut state = sound.state.borrow_mut();
            state.sounds.remove(&sound.id);
            state.actions.push(Action::StopSound(sound.id));
            Ok(())
        });
        methods.add_method("volume", |_, sound, volume: f32| {
            if volume.is_nan() {
                return Err(mlua::Error::runtime("a volume is a number from 0 to 1"));
            }
            let volume = volume.clamp(0.0, 1.0);
            let id = sound.id;
            sound
                .state
                .borrow_mut()
                .actions
                .push(Action::SoundVolume { id, volume });
            Ok(())
        });
        methods.add_method("playing", |_, sound, ()| {
            Ok(sound.state.borrow().sounds.contains(&sound.id))
        });
    }
}

/// `sounds`: playing them and stopping them.
pub(crate) fn install(lua: &Lua, state: &Rc<RefCell<State>>) -> mlua::Result<()> {
    let sounds = super::group(lua, "sounds")?;
    let shared = Rc::clone(state);
    sounds.set(
        "play",
        lua.create_function(move |_, (file, options): (String, Option<Table>)| {
            crate::api::named(&file, "a sound")?;
            let how = playing_of(options)?;
            let mut state = shared.borrow_mut();
            let id = state.next_id();
            state.sounds.insert(id);
            let owner = state.owner.clone();
            state.actions.push(Action::PlaySound {
                id,
                file,
                how,
                owner,
            });
            drop(state);
            Ok(Sound {
                id,
                state: Rc::clone(&shared),
            })
        })?,
    )?;

    let shared = Rc::clone(state);
    sounds.set(
        "fetch",
        lua.create_function(move |_, names: Vec<String>| {
            let mut state = shared.borrow_mut();
            let owner = state.owner.clone();
            state.actions.push(Action::FetchSounds { owner, names });
            Ok(())
        })?,
    )?;

    let shared = Rc::clone(state);
    sounds.set(
        "volume",
        lua.create_function(move |_, (group, volume): (String, Option<f32>)| {
            crate::api::named(&group, "a sound group")?;
            let state = &mut *shared.borrow_mut();
            if let Some(volume) = volume {
                if volume.is_nan() {
                    return Err(mlua::Error::runtime("a volume is a number from 0 to 1"));
                }
                let volume = volume.clamp(0.0, 1.0);
                state.group_volumes.set(&state.owner, &group, volume);
                state.actions.push(Action::GroupVolume {
                    group: group.clone(),
                    volume,
                });
            }
            Ok(state.group_volumes.now(&group).copied().unwrap_or(1.0))
        })?,
    )?;

    let shared = Rc::clone(state);
    sounds.set(
        "stop",
        lua.create_function(move |_, ()| {
            let mut state = shared.borrow_mut();
            state.sounds.clear();
            state.actions.push(Action::StopSounds);
            Ok(())
        })?,
    )
}

/// How a sound is to be played, as a script says.
fn playing_of(options: Option<Table>) -> mlua::Result<Playing> {
    let known = [
        "volume", "loop", "start", "finish", "fade_in", "fade_out", "pan", "group",
    ];
    super::rules::only(options.as_ref(), &known)?;
    let Some(options) = options else {
        return Ok(Playing::default());
    };
    let seconds = |key: &str| match options.get::<Option<f32>>(key)? {
        Some(seconds) if !seconds.is_finite() || seconds < 0.0 => Err(mlua::Error::runtime(
            format!("{key} is a number of seconds"),
        )),
        seconds => Ok(seconds),
    };
    let level = |key: &str, none: f32| -> mlua::Result<f32> {
        match options.get::<Option<f32>>(key)? {
            Some(level) if level.is_nan() => {
                Err(mlua::Error::runtime(format!("{key} is a number")))
            }
            level => Ok(level.unwrap_or(none)),
        }
    };
    let volume = level("volume", 1.0)?;
    let pan = level("pan", 0.0)?;
    let start = seconds("start")?.unwrap_or_default();
    let finish = seconds("finish")?;
    if let Some(end) = finish
        && end <= start
    {
        return Err(mlua::Error::runtime("finish must be after start"));
    }
    Ok(Playing {
        volume: volume.clamp(0.0, 1.0),
        looped: flag(Some(&options), "loop")?.unwrap_or(false),
        start,
        finish,
        fade_in: seconds("fade_in")?.unwrap_or_default(),
        fade_out: seconds("fade_out")?.unwrap_or_default(),
        pan: pan.clamp(-1.0, 1.0),
        group: options.get::<Option<String>>("group")?.unwrap_or_default(),
    })
}
