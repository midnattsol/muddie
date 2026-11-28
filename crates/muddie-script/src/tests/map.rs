//! The map, from scripts.

use super::*;

#[test]
fn script_can_load_the_map_from_text() {
    // A MUD with no GMCP: the room is read from its title and exits
    // lines, and identified by the title since there is no number.
    let mut engine = engine(
        r#"map.native = false
        local title
        trigger("^\\[ (.+) \\]$", function(m) title = m[1] end)
        trigger("^Exits: (.+)$", function(m)
            local exits = {}
            for direction, to in m[1]:gmatch("(%a+)=(%a+)") do exits[direction] = to end
            map.visit({id = title, name = title, area = "town", exits = exits})
        end)"#,
    );
    engine.exec("ask", "send(tostring(map.native))");
    assert_eq!(engine.take_actions(), [Action::Send("false".into())]);
    for line in [
        "[ Gate ]",
        "Exits: north=Square",
        "[ Square ]",
        "Exits: south=Gate east=Tower",
    ] {
        engine.on_line(line);
    }
    let (gate, square) = (room_id("Gate"), room_id("Square"));
    assert_eq!(
        engine.take_actions(),
        [Action::Entered(gate), Action::Entered(square)]
    );
    {
        let map = engine.map.borrow();
        assert_eq!(map.current().unwrap().name, "Square");
        assert_eq!(map.room(gate).unwrap().exits["n"].to, square);
        let (from, to) = (map.room(gate).unwrap().pos, map.room(square).unwrap().pos);
        assert_eq!((to.x - from.x, to.y - from.y), (0, 1));
    }
    engine.exec(
        "test",
        r#"local here = map.room()
        echo(`{here.name} {here.exits.s == map.id("Gate")} {map.room("Tower")}`)
        echo(table.concat(map.way("Gate"), ","))
        map.go("Gate")"#,
    );
    assert_eq!(
        engine.take_actions(),
        [
            Action::Echo("Square true nil".into()),
            Action::Echo("s".into()),
            Action::Walk(gate),
        ]
    );
}

#[test]
fn script_can_take_the_whole_map_from_the_server() {
    // The server sends each area complete: nothing is saved, and the
    // previous area is dropped when a new one arrives.
    let mut engine = engine(
        r#"map.native = false
        map.persist = false
        on("gmcp", "Area.Map", function(area)
            map.clear()
            for _, room in area.rooms do
                map.set_room({id = room.id, name = room.name, area = area.name,
                              x = room.x, y = room.y, exits = room.exits})
            end
        end)
        on("gmcp", "Area.Position", function(id) map.visit(map.room(id)) end)"#,
    );
    assert!(!engine.persist_map());
    engine.on_gmcp(
        "Area.Map",
        r#"{"name": "Docks", "rooms": [
            {"id": 1, "name": "Pier", "x": 0, "y": 0, "exits": {"e": 2}},
            {"id": 2, "name": "Wharf", "x": 1, "y": 0, "exits": {"w": 1}}]}"#,
    );
    engine.on_gmcp("Area.Position", "2");
    assert_eq!(engine.take_actions(), [Action::Entered(2)]);
    {
        let map = engine.map.borrow();
        assert_eq!(map.rooms().count(), 2);
        assert_eq!(map.current().unwrap().name, "Wharf");
        assert_eq!(map.room(2).unwrap().area, "Docks");
    }
    engine.on_gmcp(
        "Area.Map",
        r#"{"name": "Sea", "rooms": [{"id": 9, "name": "Raft", "x": 0, "y": 0}]}"#,
    );
    let map = engine.map.borrow();
    assert_eq!(map.rooms().count(), 1);
    assert!(map.current().is_none());
}

#[test]
fn script_can_edit_and_query_the_map() {
    let mut engine = engine(
        r#"map.set_room({id = 1, name = "Gate", exits = {n = 2}})
        map.set_room({id = 2, name = "Square", x = 5, y = 5, exits = {south = 1}})
        map.set_room({id = 3, name = "Old Square"})"#,
    );
    engine.exec("ask", "send(tostring(map.native))");
    assert_eq!(engine.take_actions(), [Action::Send("true".into())]);
    engine.exec(
        "test",
        r#"echo(`{map.room()} {map.way(2)} {#map.find("square")} {map.find("square")[2]}`)
        echo(table.concat(map.way(2, 1), ",") .. " " .. tostring(map.way(3, 1)))
        echo(`{map.edit_exit(2, "enter portal", {to = 3})} {map.edit_exit(9, "n", {to = 1})}`)
        echo(table.concat(map.way(3, 1), ";"))
        echo(`{map.edit_room(3, {x = 7, y = 8})} {map.room(3).x},{map.room(3).y},{map.room(3).z}`)
        echo(`{map.remove_exit(2, "enter portal")} {map.remove_room(3)} {map.room(3)}`)
        map.set_room({id = 4, name = "Detour", area = "wilds", exits = {n = 2}})
        map.edit_exit(1, "e", {to = 4})
        echo(`{map.edit_room(2, {avoid = true})} {map.room(2).avoid} {map.way(2, 1)[1]} {map.way(4, 1)[1]}`)
        echo(`{map.edit_room(4, {cost = 8})} {map.room(4).cost} {table.concat(map.areas(), "+")}`)
        map.edit_room(2, {avoid = false})
        map.edit_exit(1, "gate", {to = 2, command = "open gate;n", cost = 0})
        map.edit_exit(1, "n", {blocked = true})
        local gate = map.exit(1, "gate")
        echo(`{map.way(2, 1)[1]} {gate.custom} {gate.blocked} {map.exit(1, "n").blocked} {map.exit(1, "x")}`)
        echo(`{map.edit_exit(1, "gate", {command = ""})} {map.exit(1, "gate").command} {map.edit_exit(1, "x", {})}`)
        echo(`{map.tidy("nowhere")} {map.tidy()}`)
        panels.set("Minimap", "+-+\n| |")
        panels.clear("Minimap")
        map.visit({name = "No id"})"#,
    );
    let actions = engine.take_actions();
    let echoes: Vec<&str> = (actions.iter())
        .filter_map(|action| match action {
            Action::Echo(said) => Some(said.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        echoes,
        [
            "nil nil 2 2",
            "n nil",
            "true false",
            "n;enter portal",
            "true 7,8,0",
            "true true nil",
            "true true n e",
            "true 8 wilds",
            "open gate;n true false true nil",
            "true nil false",
            "0 0",
        ]
    );
    assert_eq!(
        actions[11..13],
        [
            Action::Panel {
                name: "Minimap".into(),
                text: Some("+-+\n| |".into())
            },
            Action::Panel {
                name: "Minimap".into(),
                text: None
            },
        ]
    );
    assert!(error_text(&actions[13..]).contains("a room needs its id"));
}

/// The text mapper example maps a room given in its expected format.
#[test]
fn text_mapper_example_maps_rooms() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/scripts");
    let mut engine = Engine::new(Rc::default()).unwrap();
    engine.load_file(&folder.join("text-mapper.luau"));
    engine.on_line("[ Market Square ]");
    engine.on_line("Exits: north=Gate east=Alley");
    let map = engine.map.borrow();
    let room = map.current().unwrap();
    assert_eq!((room.name.as_str(), room.exits.len()), ("Market Square", 2));
}

#[test]
fn script_can_follow_a_server_that_shows_rooms_by_name_only() {
    // A server in Spanish shows each room's name and exits, and the move
    // made: two rooms alike, told apart by where the player goes.
    let mut engine = engine(
        r#"map.direction_words = {n = {"norte", "n"}, s = {"sur", "s"}, e = {"este", "e"}, w = {"oeste", "o"}}
        for _, room in {{1, "Dune", {e = 2}}, {2, "Dune", {o = 1, norte = 3}}, {3, "Oasis", {sur = 2}}} do
            map.set_room({id = room[1], name = room[2], area = "desert", exits = room[3]})
        end
        on("gmcp", "Room.Actual", function(seen) map.arrive(seen) end)
        on("gmcp", "Room.Fallido", function() map.fail_move() end)"#,
    );
    engine.exec("test", r#"map.import("https://mud.example.org/map.zip")"#);
    assert_eq!(
        engine.take_actions(),
        [Action::ImportMap("https://mud.example.org/map.zip".into())]
    );
    engine.on_gmcp("Room.Actual", r#"{"name": "Dune"}"#);
    assert_eq!(engine.take_actions(), [Action::LostTrack]);
    engine.exec("test", r#"echo(table.concat(map.candidates(), ","))"#);
    assert_eq!(engine.take_actions(), [Action::Echo("1,2".into())]);
    engine.on_gmcp("Room.Actual", r#"{"name": "Dune", "came": "este"}"#);
    engine.on_gmcp(
        "Room.Actual",
        r#"{"name": "Oasis", "came": "norte", "exits": ["s"]}"#,
    );
    engine.on_gmcp("Room.Fallido", "");
    assert_eq!(
        engine.take_actions(),
        [Action::Entered(2), Action::Entered(3), Action::MoveFailed]
    );
    engine.exec(
        "test",
        r#"echo(table.concat(map.way(1), ","))
        echo(tostring(map.set_here(1)) .. " " .. tostring(map.set_here(7)))
        echo(map.exit(2, "Oeste").to)"#,
    );
    assert_eq!(
        engine.take_actions(),
        [
            Action::Echo("sur,oeste".into()),
            Action::Entered(1),
            Action::Echo("true false".into()),
            Action::Echo("1".into()),
        ]
    );
}

#[test]
fn script_can_choose_how_rooms_look() {
    let mut engine = engine(
        r##"map.set_room({id = 1, name = "Gate", colour = "#a0c020"})
        map.set_room({id = 2, name = "Square"})"##,
    );
    engine.exec(
        "test",
        r##"echo(`{map.room(1).colour} {map.room(2).colour}`)
        map.set_room({id = 1, name = "Gate", exits = {n = 2}})
        echo(`{map.room(1).colour} {map.edit_room(2, {colour = "bright red"})} {map.room(2).colour}`)
        echo(`{map.edit_room(2, {colour = 196})} {map.room(2).colour} {map.edit_room(9, {colour = 1})}`)
        echo(`{map.edit_room(2, {colour = false})} {map.room(2).colour} {pcall(map.edit_room, 1, {colour = "mauve"})}`)
        echo(`{map.room(2).shape} {map.edit_room(2, {shape = "circle"})} {map.room(2).shape} {pcall(map.edit_room, 2, {shape = "star"})} {map.edit_room(2, {shape = false})} {map.room(2).shape}`)
        echo(`[{map.room(2).symbol}] {map.edit_room(2, {symbol = "$"})} [{map.room(2).symbol}] {map.edit_room(2, {symbol = false})} [{map.room(2).symbol}]`)"##,
    );
    let echoes: Vec<String> = (engine.take_actions().into_iter())
        .filter_map(|action| match action {
            Action::Echo(said) => Some(said.text),
            _ => None,
        })
        .collect();
    assert_eq!(
        echoes,
        [
            "#a0c020 nil",
            "#a0c020 true #ff0000",
            "true #ff0000 false",
            "true nil false",
            "nil true circle false true nil",
            "[] true [$] true []",
        ]
    );
    assert_eq!(
        engine.map.borrow().room(1).unwrap().colour,
        Some([160, 192, 32])
    );
}

#[test]
fn script_offers_to_do_things_with_the_map_and_is_told_when_its_map_changed() {
    let mut engine = engine(
        r#"for _, room in {{1, "Abres la puerta sur.", {s = 2}}, {2, "Plaza", {n = 1}}} do
            map.set_room({id = room[1], name = room[2], area = "town", exits = room[3]})
        end"#,
    );
    engine.exec(
        "plugin",
        r#"action("Sync", function() map.import("https://mud.example.org/map.zip") end, {map = true})
        action("Gone", function() end, {map = true}):remove()
        action("Adding", function(on) echo(`adding {on}`) end, {checked = false, map = true})
        map.check_newer("https://mud.example.org/map.zip", function() notify(`newer, of {map.count()} rooms`) end)"#,
    );
    let actions = engine.take_actions();
    assert_eq!(
        actions.iter().filter(|a| **a == Action::MapActions).count(),
        4
    );
    let Some(Action::MapNewer { address, answer }) = actions.last().cloned() else {
        panic!("{actions:?}");
    };
    assert_eq!(address, "https://mud.example.org/map.zip");
    // Each with the script that offers it; one that switches, whether on.
    let offered = |label: &str, checked| crate::OfferedTool {
        label: label.into(),
        owner: "plugin".into(),
        checked,
        on_map: true,
    };
    assert_eq!(
        engine.map_actions(),
        [offered("Sync", None), offered("Adding", Some(false))]
    );
    assert!(engine.use_map_action("Sync") && !engine.use_map_action("Gone"));
    assert_eq!(
        engine.take_actions(),
        [Action::ImportMap("https://mud.example.org/map.zip".into())]
    );
    // Chosen, a switch is switched, and the script told to what.
    assert!(engine.use_map_action("Adding"));
    assert_eq!(engine.take_actions(), [Action::Echo("adding true".into())]);
    assert_eq!(engine.map_actions()[1].checked, Some(true));
    // Told once.
    engine.answer(answer);
    engine.answer(answer);
    assert_eq!(
        engine.take_actions(),
        [Action::Notify("newer, of 2 rooms".into())]
    );
    // A room named again keeps it, and says so.
    engine.exec(
        "test",
        r#"assert(map.edit_room(1, {name = "Puerta"}))
        assert(not map.edit_room(9, {name = "Nada"}))
        local room = map.room(1)
        assert(room.name == "Puerta" and room.renamed)
        assert(not map.room(2).renamed)"#,
    );
    assert_eq!(engine.take_actions(), []);
    // What a script offered goes with it.
    engine.unload("plugin");
    assert_eq!(engine.take_actions(), [Action::MapActions]);
    assert!(engine.map_actions().is_empty());
}

#[test]
fn script_adds_the_room_the_map_has_not_where_the_player_went() {
    let mut engine = engine(
        r#"map.direction_words = {n = {"norte", "n"}, s = {"sur", "s"}}
        map.set_room({id = 1, name = "Gate", area = "town", exits = {}})
        local function tell(id, how) echo(tostring(id) .. " " .. how) end
        on("gmcp", "Room.Nueva", function(seen) tell(map.add(seen)) end)"#,
    );
    // Not knowing where the player is, nothing is added.
    engine.on_gmcp(
        "Room.Nueva",
        r#"{"name": "Square", "exits": ["s"], "came": "norte"}"#,
    );
    engine.exec("test", "map.set_here(1)");
    engine.on_gmcp(
        "Room.Nueva",
        r#"{"name": "Square", "exits": ["s"], "came": "norte"}"#,
    );
    let made = muddie_mapper::ADDED_FROM;
    // Walking back, the gate is found, which leads there already.
    engine.on_gmcp(
        "Room.Nueva",
        r#"{"name": "Gate", "exits": ["n"], "came": "sur"}"#,
    );
    engine.on_gmcp(
        "Room.Nueva",
        r#"{"name": "Square", "exits": ["s"], "came": "norte"}"#,
    );
    engine.exec(
        "test",
        "local room = map.room() echo(tostring(room.added) .. ' ' .. room.name)
        echo(map.direction('Norte') .. ' ' .. map.direction('north') .. ' ' .. tostring(map.direction('ok')))",
    );
    assert_eq!(
        engine.take_actions(),
        [
            Action::Echo("nil lost".into()),
            Action::Entered(1),
            Action::Entered(made),
            Action::Echo(format!("{made} made").into()),
            Action::Entered(1),
            Action::Echo("1 found".into()),
            Action::Echo("nil known".into()),
            Action::Echo("false Gate".into()),
            Action::Echo("n n nil".into()),
        ]
    );
}

#[test]
fn scripts_write_notes_and_marks_as_the_user_does() {
    let mut engine = engine(r#"map.set_room({id = 1, name = "Gate", area = "town", exits = {}})"#);
    engine.exec(
        "test",
        r#"assert(map.edit_room(1, {note = "Guarded at night"}))
        assert(map.mark("Home", 1) and not map.mark("Nowhere", 9))
        echo(`{map.room(1).note} {map.marks().Home}`)
        assert(map.mark("Home"))
        echo(`{map.marks().Home} {map.go("Gate")}`)"#,
    );
    assert_eq!(
        engine.take_actions(),
        [
            Action::Echo("Guarded at night 1".into()),
            // Gone to, as the user names it, before it is said.
            Action::Walk(1),
            Action::Echo("nil true".into()),
        ]
    );
}

#[test]
fn scripts_undo_and_show_an_area_as_the_user_does() {
    let mut engine = engine(r#"map.set_room({id = 1, name = "Gate", area = "town", exits = {}})"#);
    engine.exec(
        "test",
        r#"echo(tostring(map.undo())) map.show_area("town")"#,
    );
    assert_eq!(
        engine.take_actions(),
        [
            Action::Echo("false".into()),
            Action::ShowArea("town".into())
        ]
    );
}

/// Wherever a script gives a room on the map, it may give it by its mark
/// or its name, as the user names places.
#[test]
fn a_room_is_given_by_its_mark_or_name_wherever_one_is_taken() {
    let mut engine = engine(
        r#"map.set_room({id = 1, name = "Gate", exits = {n = 2}})
        map.set_room({id = 2, name = "Square", exits = {s = 1}})"#,
    );
    engine.exec(
        "test",
        r#"echo(`{map.mark("well", "Square")} {map.room("well").name} {map.set_here("gate")} {map.room().id}`)
        echo(`{map.edit_room("well", {note = "dry"})} {map.room(2).note} {map.remove_room("Square")} {map.room(2)}`)"#,
    );
    let echoed: Vec<Action> = engine.take_actions();
    assert_eq!(
        echoed,
        [
            Action::Entered(1),
            Action::Echo("true Square true 1".into()),
            Action::Echo("true dry true nil".into()),
        ]
    );
}

/// What is set of the map and the session is set as fields, read back as it
/// is, put back with nil and gone with its script.
#[test]
fn what_is_set_of_the_map_is_set_as_fields() {
    let mut engine = engine("");
    let ask = |engine: &mut Engine| {
        engine.exec(
            "ask",
            r#"send(`{map.native} {map.persist} {map.learn} {map.language} {map.names.region}{map.names.exits} {map.direction_words.n and map.direction_words.n[1]} {session.separator}`)"#,
        );
        let actions = engine.take_actions();
        let sent = actions.into_iter().find_map(|action| match action {
            Action::Send(text) => Some(text),
            Action::Error(error) => Some(error),
            _ => None,
        });
        sent.unwrap()
    };
    let unset = "true true false nil nilnil nil ;";
    assert_eq!(ask(&mut engine), unset);
    let set = r#"map.native = false map.persist = false map.learn = true map.language = "es"
        map.names = {region = ":", exits = "[]"} map.direction_words = {n = "norte"} session.separator = "|""#;
    let as_set = "false false true es :[] norte |";
    engine.exec("one", set);
    assert_eq!(ask(&mut engine), as_set);
    engine.unload("one");
    assert_eq!(ask(&mut engine), unset);
    engine.exec("one", set);
    engine.exec(
        "one",
        r#"map.native = nil map.persist = nil map.learn = nil map.language = nil
        map.names = nil map.direction_words = nil session.separator = nil"#,
    );
    assert_eq!(ask(&mut engine), unset);
    // Words for directions take the place of those there were.
    engine.exec(
        "one",
        r#"map.direction_words = {n = "norte"} map.direction_words = {s = "sur"}"#,
    );
    assert_eq!(engine.map().borrow().command_for("n"), "n");
    for (code, said) in [
        (
            "map.lern = true",
            "there is no map.lern to set; there are native",
        ),
        ("local x = map.lern", "there is no map.lern"),
        ("map.learn = 1", "map.learn is true or false"),
        ("map.names = 1", "map.names is a table"),
        ("map.language = {}", "map.language is a text"),
        ("session.host = 'x'", "session.host is asked for, not set"),
        (
            r#"gauges.set("L", {kind = "light"})"#,
            "needs on, true or false",
        ),
        (
            r#"gauges.set("L", {value = 1, max = 2, step = {}})"#,
            "there is no option step here",
        ),
    ] {
        engine.take_actions();
        engine.exec("t", code);
        let actions = engine.take_actions();
        assert!(error_text(&actions).contains(said), "{code}: {actions:?}");
    }
}

/// The exits of a room are got, changed and taken away by any name of the
/// room, a mark too, as every room is given; and taking one away says
/// whether there was one.
#[test]
fn exits_are_of_a_room_however_it_is_named() {
    let mut engine = engine(
        r#"map.set_room({id = 1, name = "Casa", area = "pueblo", exits = {n = 2}})
        map.set_room({id = 2, name = "Calle", area = "pueblo", exits = {s = 1}})
        map.mark("home", 1)"#,
    );
    engine.exec(
        "t",
        r#"echo(`{map.exit("home", "n").to} {map.edit_exit("home", "e", {to = "Calle"})} {map.exit(1, "e").to}`)
        echo(`{map.remove_exit("home", "w")} {map.remove_exit("home", "e")} {map.exit(1, "e")}`)
        echo(`{map.id("home")} {map.id("Calle")} {map.id(2)} {map.id("nowhere")} {map.id(99)}`)"#,
    );
    assert_eq!(
        engine.take_actions(),
        [
            Action::Echo("2 true 2".into()),
            Action::Echo("false true nil".into()),
            Action::Echo("1 2 2 nil nil".into())
        ]
    );
}
