//! What a plugin lets the player choose, declared, and what it keeps for
//! itself.

use super::*;

fn echoed(engine: &mut Engine) -> Vec<String> {
    (engine.take_actions().into_iter())
        .filter_map(|action| match action {
            Action::Echo(said) => Some(said.text),
            Action::Error(message) => Some(format!("error: {message}")),
            _ => None,
        })
        .collect()
}

#[test]
fn a_plugin_declares_its_settings_and_follows_them_whoever_changes_them() {
    let file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/plugins-settings.json");
    let _ = std::fs::remove_file(&file);
    let mut engine = engine("");
    engine.use_plugins_file(file.clone());
    engine.know_place("/p/Reinos/sounds.luau", "Reinos/sounds", Some("Reinos"));
    engine.exec(
        "/p/Reinos/sounds.luau",
        r#"echo(tostring(settings.define("sounds", {kind = "switch", default = true,
            label = {en = "Sounds", es = "Sonidos"}})))
        settings.define("mode", {kind = "choice", default = "combat", label = "Mode",
            choices = {{value = "combat", label = "Combat"}, {value = "xp", label = "Experience"}}})
        settings.define("volume", {kind = "number", default = 100, min = 0, max = 100, step = 5, label = "Volume"})
        on("setting", "mode", function(value, name) echo(`{name} is {value}`) end)
        settings.mode = "xp"
        store.told = 3"#,
    );
    assert_eq!(echoed(&mut engine), ["true", "mode is xp"]);
    // Listed with what each may be, as the player and the AI see them.
    let shown = engine.settings_declared();
    assert_eq!(shown.len(), 3);
    assert_eq!(
        (shown[1].group.as_str(), shown[1].value.clone()),
        ("Reinos", serde_json::json!("xp"))
    );
    assert_eq!(
        shown[1].choices[1],
        ("xp".to_owned(), "Experience".to_owned())
    );
    assert_eq!(shown[2].range, Some((0.0, 100.0, 5.0)));
    // Changed from outside: checked, and told.
    assert!(
        engine
            .change_setting("Reinos", "volume", serde_json::json!(140))
            .unwrap_err()
            .contains("from 0 to 100")
    );
    assert!(
        engine
            .change_setting("Reinos", "mode", serde_json::json!("idle"))
            .unwrap_err()
            .contains("one of combat, xp")
    );
    engine
        .change_setting("Reinos", "mode", serde_json::json!("combat"))
        .unwrap();
    assert_eq!(echoed(&mut engine), ["mode is combat"]);
    // Kept apart from the player's variables, and read back.
    let kept: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(kept["Reinos"]["settings"]["mode"], "combat");
    assert_eq!(kept["Reinos"]["store"]["told"], 3);
    assert!(engine.variables().is_empty());
    let mut again = super::engine("");
    again.use_plugins_file(file.clone());
    again.know_place("/p/Reinos/modes.luau", "Reinos/modes", Some("Reinos"));
    again.exec(
        "/p/Reinos/modes.luau",
        r#"settings.define("mode", {kind = "choice", default = "combat", label = "Mode",
            choices = {{value = "combat", label = "Combat"}, {value = "xp", label = "Experience"}}})
        echo(`{settings.mode} {store.told}`)"#,
    );
    assert_eq!(echoed(&mut again), ["combat 3"]);
    // What goes with its script is no longer listed.
    again.unload("/p/Reinos/modes.luau");
    assert!(again.settings_declared().is_empty());
    let _ = std::fs::remove_file(&file);
}

#[test]
fn what_a_setting_may_not_be_is_said() {
    for (code, said) in [
        (
            r#"settings.define("x", {kind = "flag", default = true, label = "X"})"#,
            "switch, choice, number, text or secret",
        ),
        (
            r#"settings.define("x", {kind = "switch", default = 1, label = "X"})"#,
            "its default: x is a switch",
        ),
        (
            r#"settings.define("x", {kind = "switch", default = true})"#,
            "needs a label",
        ),
        (
            r#"settings.define("x", {kind = "number", default = 1, label = "X"})"#,
            "needs its min and max",
        ),
        (
            r#"settings.define("x", {kind = "choice", default = "a", label = "X"})"#,
            "needs its choices",
        ),
        (
            r#"settings.define("x", {kind = "text", default = "", label = "X", choices = {}})"#,
            "choices are for",
        ),
        (
            r#"settings.define("x", {kind = "text", default = "", label = "X", lable = "Y"})"#,
            "no option lable",
        ),
        (
            r#"local _ = settings.nothing"#,
            "declare it with settings.define",
        ),
        (
            r#"settings.define("x", {kind = "switch", default = true, label = "X"}) settings.x = "yes""#,
            "x is a switch",
        ),
        (
            r#"store.f = function() end"#,
            "store.f: function cannot be kept",
        ),
    ] {
        let mut engine = engine("");
        engine.exec("t", code);
        let actions = engine.take_actions();
        assert!(error_text(&actions).contains(said), "{code}: {actions:?}");
    }
}

/// What the audit found of settings: two scripts of one plugin declaring
/// one; a plugin with a dot in its name; 3 and 3.0; nil for the default;
/// steps; the name define; going through the store.
#[test]
fn settings_hold_up_at_their_edges() {
    let mut engine = super::engine("");
    engine.know_place("/p/R.L/a.luau", "R.L/a", Some("R.L"));
    engine.know_place("/p/R.L/b.luau", "R.L/b", Some("R.L"));
    let spec = r#"{kind = "number", default = 3, min = 0, max = 10, label = "V"}"#;
    engine.exec("/p/R.L/a.luau", &format!(r#"settings.define("v", {spec}) on("setting", "v", function(v, n) echo(`{{n}} {{v}}`) end)"#));
    engine.exec("/p/R.L/b.luau", &format!(r#"settings.define("v", {spec})"#));
    engine.unload("/p/R.L/b.luau");
    assert_eq!(engine.settings_declared().len(), 1, "a's goes on");
    // 3.0 is 3: nothing changes, and nothing is told.
    engine
        .change_setting("R.L", "v", serde_json::json!(3.0))
        .unwrap();
    engine
        .change_setting("R.L", "v", serde_json::json!(7))
        .unwrap();
    engine.exec("/p/R.L/a.luau", "settings.v = nil");
    assert_eq!(echoed(&mut engine), ["v 7", "v 3"]);
    // Forgotten, not kept as the default: a default declared anew is it.
    let spec5 = r#"{kind = "number", default = 5, min = 0, max = 10, label = "V"}"#;
    engine.exec(
        "/p/R.L/a.luau",
        &format!(r#"settings.define("v", {spec5}) echo(settings.v)"#),
    );
    assert_eq!(echoed(&mut engine), ["5"]);
    for (code, said) in [
        ("settings.v = 3.5", "in steps of 1"),
        (
            r#"settings.define("define", {kind = "switch", default = true, label = "D"})"#,
            "cannot be called define",
        ),
        (
            r#"settings.define("w", {kind = "number", default = 1, min = 0, max = 9, step = 0, label = "W"})"#,
            "step is more than 0",
        ),
    ] {
        engine.exec("/p/R.L/a.luau", code);
        let actions = engine.take_actions();
        assert!(error_text(&actions).contains(said), "{code}: {actions:?}");
    }
    engine.exec(
        "/p/R.L/a.luau",
        "store.a = 1 store.b = 2 local n = 0 for _ in store do n += 1 end echo(n)",
    );
    assert_eq!(echoed(&mut engine), ["2"]);
}

/// Secrets kept where the frontend keeps passwords, in memory here.
#[derive(Clone, Default)]
struct Keeper(std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, String>>>);

impl crate::Secrets for Keeper {
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        Ok(self.0.borrow().get(key).cloned())
    }
    fn set(&self, key: &str, value: Option<&str>) -> Result<(), String> {
        match value {
            Some(value) => drop(self.0.borrow_mut().insert(key.to_owned(), value.to_owned())),
            None => drop(self.0.borrow_mut().remove(key)),
        }
        Ok(())
    }
}

/// A secret is kept apart from the plugins' file, read by the plugin, and
/// shown only as set or not; it has no default; null forgets it.
#[test]
fn a_secret_is_kept_apart_and_shown_only_as_set() {
    let file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/plugins-secrets.json");
    let _ = std::fs::remove_file(&file);
    let keeper = Keeper::default();
    keeper
        .0
        .borrow_mut()
        .insert("Svc/token".to_owned(), "abc".to_owned());
    let mut engine = engine("");
    engine.use_plugins_file(file.clone());
    engine.use_secrets(Box::new(keeper.clone()));
    engine.know_place("/p/Svc/a.luau", "Svc/a", Some("Svc"));
    engine.exec(
        "/p/Svc/a.luau",
        r#"settings.define("token", {kind = "secret", label = "Token"})
        echo(settings.token)
        on("setting", "token", function(value) echo("now " .. value) end)"#,
    );
    assert_eq!(echoed(&mut engine), ["abc"]);
    assert_eq!(engine.settings_declared()[0].value, serde_json::json!(true));
    engine
        .change_setting("Svc", "token", serde_json::json!("xyz"))
        .unwrap();
    assert_eq!(echoed(&mut engine), ["now xyz"]);
    assert_eq!(
        keeper.0.borrow().get("Svc/token").map(String::as_str),
        Some("xyz")
    );
    assert!(
        !std::fs::read_to_string(&file)
            .unwrap_or_default()
            .contains("xyz")
    );
    assert!(
        engine
            .change_setting("Svc", "token", serde_json::json!(3))
            .is_err()
    );
    engine
        .change_setting("Svc", "token", serde_json::Value::Null)
        .unwrap();
    assert_eq!(echoed(&mut engine), ["now "]);
    assert!(keeper.0.borrow().is_empty());
    assert_eq!(
        engine.settings_declared()[0].value,
        serde_json::json!(false)
    );
    engine.exec(
        "/p/Svc/a.luau",
        r#"settings.define("other", {kind = "secret", label = "O", default = "x"})"#,
    );
    assert!(echoed(&mut engine)[0].contains("has no default"));
}
