//! Regression tests for bug fixes in `muddie-script`.

use super::*;

#[test]
fn timer_overflow_returns_runtime_error_instead_of_panicking() {
    let mut engine = Engine::new(Rc::default()).unwrap();
    engine.exec("test", "after(1e19, function() end)");
    assert!(error_text(&engine.take_actions()).contains("too large"));

    engine.exec("test", "every(1e19, function() end)");
    assert!(error_text(&engine.take_actions()).contains("too large"));
}

#[test]
fn sound_validation_rejects_nan_inverted_range_and_empty_group() {
    let mut engine = Engine::new(Rc::default()).unwrap();
    engine.exec("test", r#"s = sounds.play("hit")"#);
    engine.take_actions();

    engine.exec("test", "s:volume(0/0)");
    assert!(error_text(&engine.take_actions()).contains("volume"));

    engine.exec("test", r#"sounds.play("hit", { start = 5, finish = 3 })"#);
    assert!(error_text(&engine.take_actions()).contains("finish"));

    engine.exec("test", r#"sounds.play("hit", { start = 5, finish = 5 })"#);
    assert!(error_text(&engine.take_actions()).contains("finish"));

    engine.exec("test", r#"sounds.volume("", 0.5)"#);
    assert!(!engine.take_actions().is_empty());
}

#[test]
fn wait_bad_timeout_does_not_leak_listener() {
    let mut engine = engine(
        r#"trigger("go", function()
            local ok = pcall(wait, "line", "never", { timeout = -1 })
            send(tostring(ok))
        end)"#,
    );
    engine.on_line("go");
    assert_eq!(engine.take_actions(), [send("false")]);
    assert!(engine.state.borrow().waiting.is_empty());
}

#[test]
fn made_enabled_is_read_only_for_map_actions() {
    let mut engine = Engine::new(Rc::default()).unwrap();
    engine.exec("test", r#"a = action("Heal", function() end)"#);
    engine.take_actions();
    engine.exec("test", "send(tostring(a:enabled()))");
    assert_eq!(engine.take_actions(), [send("true")]);
}

#[test]
fn settings_define_deduplicates_across_plugin_scripts_and_validates_bounds() {
    let mut engine = Engine::new(Rc::default()).unwrap();
    engine.know_place("plug/a.luau", "plug/a", Some("plug"));
    engine.know_place("plug/b.luau", "plug/b", Some("plug"));

    let define = r#"settings.define("level", {
        kind = "number",
        label = "Level",
        default = 5,
        min = 1,
        max = 10,
    })"#;
    engine.exec("plug/a.luau", define);
    engine.exec("plug/b.luau", define);
    assert_eq!(engine.take_actions(), []);
    assert_eq!(engine.settings_declared().len(), 1);

    // Non-finite min/max rejected.
    engine.exec(
        "plug/a.luau",
        r#"settings.define("bad1", {
            kind = "number",
            label = "Bad",
            default = 0,
            min = -math.huge,
            max = 10,
        })"#,
    );
    assert!(error_text(&engine.take_actions()).contains("finite"));

    // min/max/step rejected on non-number settings.
    engine.exec(
        "plug/a.luau",
        r#"settings.define("bad2", {
            kind = "switch",
            label = "Bad",
            default = true,
            min = 0,
        })"#,
    );
    assert!(error_text(&engine.take_actions()).contains("number"));

    // settings.__newindex runs keepable() and rejects functions cleanly.
    engine.exec("plug/a.luau", "settings.level = function() end");
    assert!(error_text(&engine.take_actions()).contains("settings.level"));
}

#[test]
fn store_serializes_arrays_without_array_metatable() {
    let mut engine = Engine::new(Rc::default()).unwrap();
    engine.exec(
        "test",
        r#"store.items = { "a", "b" }
        send(tostring(getmetatable(store.items) == nil))
        send(store.items[1] .. store.items[2])"#,
    );
    assert_eq!(engine.take_actions(), [send("true"), send("ab")]);
}

#[test]
fn unload_evicts_required_module_cache_and_sources() {
    let dir = std::env::temp_dir().join(format!("muddie-req-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    let script = dir.join("main.luau");
    let module = dir.join("lib").join("helper.luau");
    std::fs::write(&module, "return { v = 1 }").unwrap();
    std::fs::write(
        &script,
        r#"local h = require("helper"); send(tostring(h.v))"#,
    )
    .unwrap();

    let mut engine = Engine::new(Rc::default()).unwrap();
    engine.load_file(&script);
    assert_eq!(engine.take_actions(), [send("1")]);
    assert_eq!(engine.state.borrow().modules.len(), 1);

    engine.unload_file(&script);
    assert!(engine.state.borrow().modules.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn map_actions_deduplicates_by_active_language() {
    crate::api::set_interface_language("en");
    let mut engine = Engine::new(Rc::default()).unwrap();
    engine.exec(
        "test",
        r#"action({ en = "Heal" }, function() send("first") end)
        action({ en = "Heal", es = "Curar" }, function() send("second") end)"#,
    );
    engine.take_actions();
    let offered = engine.map_actions();
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].label, "Heal");
    assert!(engine.use_map_action("Heal"));
    assert_eq!(engine.take_actions(), [send("second")]);
}

#[test]
fn macro_commands_and_on_key_respect_session_separator() {
    let mut engine = engine(
        r#"session.separator = "|"
        macro("f1", "a;b|c")"#,
    );
    assert_eq!(
        engine.macro_commands("f1"),
        Some(vec!["a;b".to_owned(), "c".to_owned()])
    );
    assert!(engine.on_key("f1"));
    assert_eq!(engine.take_actions(), [send("a;b"), send("c")]);

    engine.exec("test", "session.separator = false");
    assert_eq!(engine.macro_commands("f1"), Some(vec!["a;b|c".to_owned()]));
}

#[test]
fn session_unknown_field_error_has_comma() {
    let mut engine = Engine::new(Rc::default()).unwrap();
    engine.exec("test", "local _ = session.nope");
    assert!(error_text(&engine.take_actions()).contains("game_aloud, feed and completions"));
}

#[test]
fn atomic_write_cleans_up_temp_file_on_error() {
    let dir = std::env::temp_dir().join(format!("muddie-atomic-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let target = dir.join("blocked.json");
    std::fs::create_dir_all(&target).unwrap();

    assert!(crate::state::write_atomic(&target, "{}").is_err());
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "leftover tmp files: {leftovers:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
