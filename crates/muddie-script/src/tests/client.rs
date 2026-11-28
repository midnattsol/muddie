//! What scripts are told of the client, and ask of it: the room the player
//! moves to, a list to choose from, the clipboard, and whether the game is
//! read aloud.

use super::*;

fn echoes(actions: Vec<Action>) -> Vec<String> {
    (actions.into_iter())
        .filter_map(|action| match action {
            Action::Echo(said) => Some(said.text),
            _ => None,
        })
        .collect()
}

#[test]
fn a_script_is_told_when_the_player_is_in_another_room() {
    let mut engine =
        engine(r#"on("room", function(room, from) echo(`{room.name} {room.id} from {from}`) end)"#);
    // Nothing while the map does not know where the player is.
    engine.tick(Instant::now());
    assert_eq!(engine.take_actions(), []);
    engine.exec(
        "map",
        r#"map.visit({id = 1, name = "Gate"}) map.visit({id = 1, name = "Gate"})"#,
    );
    engine.tick(Instant::now());
    engine.exec("map", r#"map.visit({id = 2, name = "Square"})"#);
    engine.tick(Instant::now());
    // The same room again is no move.
    engine.tick(Instant::now());
    let said = echoes(engine.take_actions());
    assert_eq!(said, ["Gate 1 from nil", "Square 2 from 1"]);
    // Waited for, as anything listened to.
    engine.exec(
        "walker",
        r#"coroutine.wrap(function() local room = wait("room") echo("now in " .. room.name) end)()"#,
    );
    engine.exec("map", r#"map.visit({id = 3, name = "Tower"})"#);
    engine.tick(Instant::now());
    let said = echoes(engine.take_actions());
    assert!(said.contains(&"now in Tower".to_owned()), "{said:?}");
}

#[test]
fn a_script_offers_a_list_and_is_told_what_was_chosen() {
    let mut engine = engine("");
    engine.exec(
        "tells",
        r#"choose({"Ana", {text = "Bob", about = {en = "2 tells", es = "2 telepatías"}}},
            function(index, text) echo(`{index} {text}`) end,
            {title = "Reply to"})"#,
    );
    let actions = engine.take_actions();
    let [Action::Choose { id, title, items }] = actions.as_slice() else {
        panic!("{actions:?}");
    };
    assert_eq!(title, "Reply to");
    assert_eq!(
        items,
        &[
            ("Ana".to_owned(), String::new()),
            ("Bob".to_owned(), "2 tells".to_owned())
        ]
    );
    engine.chosen(*id, Some((1, "Bob")));
    assert_eq!(echoes(engine.take_actions()), ["2 Bob"]);
    // Told once: an answer after that is nothing.
    engine.chosen(*id, Some((0, "Ana")));
    assert_eq!(engine.take_actions(), []);
    // Closed without choosing, it is told nothing was chosen.
    engine.exec(
        "tells",
        r#"choose({"Ana"}, function(index) echo(tostring(index)) end)"#,
    );
    let Some(Action::Choose { id, title, .. }) = engine.take_actions().pop() else {
        panic!("nothing offered");
    };
    assert_eq!(title, "");
    engine.chosen(id, None);
    assert_eq!(echoes(engine.take_actions()), ["nil"]);
    for (code, said) in [
        (
            "choose({}, function() end)",
            "choose is given nothing to choose from",
        ),
        (
            "choose({true}, function() end)",
            "an item to choose is a text",
        ),
        ("choose({'a'}, function() end, {tittle = 'x'})", "tittle"),
    ] {
        engine.exec("t", code);
        let actions = engine.take_actions();
        let error = error_text(&actions);
        assert!(error.contains(said), "{code}: {error}");
    }
}

#[test]
fn a_script_copies_and_reads_back_what_muddie_copied() {
    let mut engine = engine("");
    engine.exec("t", "echo(tostring(clipboard.get()))");
    assert_eq!(echoes(engine.take_actions()), ["nil"]);
    engine.exec("t", r#"clipboard.set("2235(3221)") echo(clipboard.get())"#);
    assert_eq!(
        engine.take_actions(),
        [
            Action::Copy("2235(3221)".into()),
            Action::Echo("2235(3221)".into())
        ]
    );
    // What the player copied with the review keys, too.
    engine.copied("Ana tells you: hola");
    engine.exec("t", "echo(clipboard.get())");
    assert_eq!(echoes(engine.take_actions()), ["Ana tells you: hola"]);
}

#[test]
fn a_script_has_the_game_read_aloud_or_not_until_it_goes() {
    let mut engine = engine("");
    engine.exec("t", "echo(tostring(session.game_aloud))");
    assert_eq!(echoes(engine.take_actions()), ["true"]);
    engine.exec(
        "modes.luau",
        "session.game_aloud = false echo(tostring(session.game_aloud))",
    );
    assert_eq!(
        engine.take_actions(),
        [Action::Reading(false), Action::Echo("false".into())]
    );
    // Gone with the script that silenced it, the game is read again.
    engine.unload("modes.luau");
    assert_eq!(engine.take_actions(), [Action::Reading(true)]);
    // The player's own choice is told, and not undone with a script.
    engine.set_reading(false);
    engine.exec("other.luau", "echo(tostring(session.game_aloud))");
    engine.unload("other.luau");
    assert_eq!(echoes(engine.take_actions()), ["false"]);
    engine.exec("t", "session.game_aloud = 1");
    let actions = engine.take_actions();
    assert!(error_text(&actions).contains("session.game_aloud is true or false"));
}

#[test]
fn a_sound_is_put_to_a_side_in_a_group_and_made_quieter_as_it_plays() {
    let mut engine = engine("");
    engine.exec(
        "ambient.luau",
        r#"local wind = sounds.play("wind.ogg", {loop = true, pan = -0.5, group = "ambient", volume = 0.8})
        wind:volume(0.3)
        echo(tostring(sounds.volume("ambient")))
        echo(tostring(sounds.volume("ambient", 0.5)))"#,
    );
    let actions = engine.take_actions();
    let Some(Action::PlaySound { id, how, .. }) = actions.first() else {
        panic!("{actions:?}");
    };
    assert_eq!(
        (how.pan, how.group.as_str(), how.volume),
        (-0.5, "ambient", 0.8)
    );
    assert_eq!(
        actions[1..],
        [
            Action::SoundVolume {
                id: *id,
                volume: 0.3
            },
            Action::Echo("1".into()),
            Action::GroupVolume {
                group: "ambient".into(),
                volume: 0.5
            },
            Action::Echo("0.5".into()),
        ]
    );
    // Gone with the script, the group is as loud as before.
    engine.unload("ambient.luau");
    let actions = engine.take_actions();
    assert!(
        actions.contains(&Action::GroupVolume {
            group: "ambient".into(),
            volume: 1.0
        }),
        "{actions:?}"
    );
    engine.exec("t", r#"sounds.play("x.ogg", {pann = 1})"#);
    let actions = engine.take_actions();
    assert!(error_text(&actions).contains("pann"));
}

#[test]
fn an_action_is_offered_in_the_palette_and_one_of_the_map_on_the_map_too() {
    let mut engine = engine("");
    engine.exec(
        "modes.luau",
        r#"action({en = "Next mode", es = "Siguiente modo"}, function() echo("next") end)
        quiet = action("Quiet", function(on) echo(tostring(on)) end, {checked = false})
        action("Sync the map", function() end, {map = true})"#,
    );
    let offered: Vec<(String, bool, Option<bool>)> = (engine.map_actions().into_iter())
        .map(|tool| (tool.label, tool.on_map, tool.checked))
        .collect();
    assert_eq!(
        offered,
        [
            ("Next mode".to_owned(), false, None),
            ("Quiet".to_owned(), false, Some(false)),
            ("Sync the map".to_owned(), true, None),
        ]
    );
    assert!(engine.use_map_action("Quiet"));
    assert!(engine.use_map_action("Next mode"));
    let said = echoes(engine.take_actions());
    assert_eq!(said, ["true", "next"]);
    // Made as a trigger is: ticked, switched off, taken away; one with no
    // function is a mistake, not a way to take it away.
    engine.exec("modes.luau", r#"echo(tostring(quiet:check(false)))"#);
    assert_eq!(engine.map_actions()[1].checked, Some(false));
    engine.exec("modes.luau", r#"quiet:disable()"#);
    assert!(!engine.use_map_action("Quiet") && engine.map_actions().len() == 2);
    engine.exec(
        "modes.luau",
        r#"quiet:enable() echo(tostring(quiet:remove()))"#,
    );
    assert_eq!(engine.map_actions().len(), 2);
    engine.exec("modes.luau", r#"action("Quiet")"#);
    let actions = engine.take_actions();
    assert!(
        actions.contains(&Action::Echo("true".into())),
        "{actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::Error(said) if said.contains(":remove()"))),
        "{actions:?}"
    );
}

/// A mistake in calling a function of Muddie's is said where it was
/// called, with the whole name of what was called and what was wrong, in
/// plain words.
#[test]
fn a_mistake_says_where_what_and_why() {
    let mut engine = engine("");
    let mut told = |code: &str| {
        engine.exec("myscript.luau", code);
        error_text(&engine.take_actions()).to_owned()
    };
    assert_eq!(
        told("local a = 1\n\nafter(-1, function() end)"),
        "myscript.luau:3: after: the time must be a positive number"
    );
    assert_eq!(
        told("local function go() send(nil) end\ngo()"),
        "myscript.luau:1: send: argument 1: expected text, not nil"
    );
    // Of two calls, which failed is not guessed at.
    assert_eq!(
        told("local f = after\necho(f(-1, function() end))"),
        "myscript.luau:2: the time must be a positive number"
    );
    let said = told(r#"gauges.set("HP", {kind = "bar", value = "x", nope = 1})"#);
    assert!(
        said.starts_with("myscript.luau:1: gauges.set: there is no option nope here"),
        "{said}"
    );
}

/// What two scripts set for all, the last has its way; when it goes, what
/// the one before set is back, not lost.
#[test]
fn what_another_script_set_is_back_when_the_last_goes() {
    let mut engine = engine("");
    engine.exec(
        "a.luau",
        r#"map.learn = true
        session.separator = "|"
        session.game_aloud = false
        session.completions("w", {"alpha"})
        sounds.volume("combat", 0.3)
        gauges.set("Same", {value = 1, max = 10})
        action("Same", function() echo("a's") end)
        macro("ctrl+k", function() echo("a's key") end)
        panels.add("P", "a's")"#,
    );
    engine.exec(
        "b.luau",
        r#"map.learn = false
        session.separator = "!"
        session.game_aloud = true
        session.completions("w", {"beta"})
        sounds.volume("combat", 0.9)
        gauges.set("Same", {value = 2, max = 10})
        action("Same", function() echo("b's") end)
        macro("ctrl+k", function() echo("b's key") end)
        panels.add("P", "b's")"#,
    );
    assert!(engine.on_key("ctrl+k") && engine.use_map_action("Same"));
    engine.take_actions();
    engine.unload("b.luau");
    let after = engine.take_actions();
    engine.exec(
        "t",
        r#"echo(`{map.learn} {session.separator} {session.game_aloud} {sounds.volume("combat")} {gauges.get("Same").value}`)"#,
    );
    assert_eq!(
        engine.take_actions(),
        [Action::Echo("true | false 0.30000001192092896 1".into())]
    );
    assert_eq!(engine.completions(), ["alpha"]);
    assert!(engine.on_key("ctrl+k") && engine.use_map_action("Same"));
    let echoed: Vec<String> = (engine.take_actions().into_iter())
        .filter_map(|action| match action {
            Action::Echo(said) => Some(said.text),
            _ => None,
        })
        .collect();
    assert_eq!(echoed, ["a's key", "a's"]);
    // Told to the frontend: the volume and the gauge as a's, the game not
    // read; and the panel a's still writes to stays.
    assert!(
        after.contains(&Action::GroupVolume {
            group: "combat".into(),
            volume: 0.3
        }),
        "{after:?}"
    );
    assert!(after.contains(&Action::Reading(false)), "{after:?}");
    assert!(
        after
            .iter()
            .any(|action| matches!(action, Action::Gauge { owner, .. } if owner == "a.luau")),
        "{after:?}"
    );
    assert!(
        !after
            .iter()
            .any(|action| matches!(action, Action::Panel { text: None, .. })),
        "{after:?}"
    );
}

/// A script reads the API and the Muddie it runs under, and cannot change
/// them.
#[test]
fn a_script_knows_its_api_and_muddie() {
    let mut engine = engine("");
    engine.exec("t", "echo(`{muddie.api} {muddie.version}`)");
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        engine.take_actions(),
        [Action::Echo(format!("1 {version}").into())]
    );
    engine.exec("t", "muddie.api = 2");
    let actions = engine.take_actions();
    assert!(error_text(&actions).contains("readonly"), "{actions:?}");
}

/// A script reads where it is, as the frontend told, in what it made too;
/// one not told of is known by its file's name.
#[test]
fn a_script_reads_where_it_is() {
    let mut engine = engine("");
    engine.know_place(
        "/profile/scripts/Reinos/modes.luau",
        "Reinos/modes",
        Some("Reinos"),
    );
    engine.exec(
        "/profile/scripts/Reinos/modes.luau",
        r#"echo(`{script.place} {script.folder} {script.plugin}`)
        trigger("^ping$", function() echo(script.folder .. "/Pong") end)"#,
    );
    engine.exec(
        "/elsewhere/init.luau",
        r#"echo(`{script.place} [{script.folder}] {script.plugin}`)"#,
    );
    engine.on_line("ping");
    let echoed: Vec<String> = (engine.take_actions().into_iter())
        .filter_map(|action| match action {
            Action::Echo(said) => Some(said.text),
            _ => None,
        })
        .collect();
    assert_eq!(
        echoed,
        ["Reinos/modes Reinos Reinos", "init [] nil", "Reinos/Pong"]
    );
    engine.exec("t", "script.place = 'x'");
    let actions = engine.take_actions();
    assert!(error_text(&actions).contains("not set"), "{actions:?}");
}
