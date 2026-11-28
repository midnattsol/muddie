//! What a plugin lets the player choose: in its tab, in the palette, and
//! for the AI, each the same setting.

use super::*;
use crate::plugins::{store, unpack::Files};

const SCRIPT: &str = r#"
settings.define("sounds", {kind = "switch", default = true, label = {en = "Its sounds", es = "Sus sonidos"}})
settings.define("mode", {kind = "choice", default = "combat", label = "Mode",
    choices = {{value = "combat", label = "Combat"}, {value = "xp", label = "Experience"}}})
on("setting", "mode", function(mode) echo("mode " .. mode) end)
"#;

fn temp(name: &str) -> Profiles {
    let dir = std::env::temp_dir().join(format!("muddie-psettings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Profiles::at(dir)
}

#[test]
fn what_a_plugin_lets_choose_is_in_its_tab_the_palette_and_for_the_ai() {
    let profiles = temp("all");
    let files = Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"Pack\"\ndefault_on = true\napi = 1\n".to_vec(),
        ),
        ("Pack.luau".to_owned(), SCRIPT.as_bytes().to_vec()),
    ]);
    store::put(&profiles.official_dir(), "pack", &files).unwrap();
    profiles.save("P", &Profile::default()).unwrap();
    let mut harness = window(Some(profiles.clone()));
    assert!(
        harness
            .state_mut()
            .tab_mut()
            .select_profile(Some("P".into()))
    );
    harness.run_steps(2);
    // For the AI: what each is, and what it may be.
    let told = harness.state().tab().plugin_text("Pack").unwrap();
    assert!(
        told.contains("sounds: Its sounds = true; may be true or false"),
        "{told}"
    );
    assert!(
        told.contains("mode: Mode = \"combat\"; may be combat (Combat), xp (Experience)"),
        "{told}"
    );
    // In the palette: chosen there, the plugin follows it, and it is kept.
    let app = harness.state_mut().tab_mut();
    let acts = app.palette_acts();
    let xp = (acts.iter())
        .find(|item| item.usage == "Mode: Experience")
        .expect("each way of the choice");
    assert!(
        acts.iter()
            .any(|item| item.usage == "Mode: Combat (chosen)")
    );
    let act = xp.act.clone().unwrap();
    let ctx = harness.ctx.clone();
    harness.state_mut().tab_mut().act(act, &ctx);
    harness.run_steps(1);
    assert!(
        output_lines(harness.state_mut().tab_mut())
            .iter()
            .any(|line| line == "mode xp")
    );
    let kept = std::fs::read_to_string(profiles.plugins_data_path("P")).unwrap();
    assert!(kept.contains("\"mode\": \"xp\""), "{kept}");
    // As the AI or the tab changes it: checked, in every session of it.
    let app = harness.state_mut();
    let wrong = app.change_plugin_setting("P", "Pack", "mode", serde_json::json!("idle"));
    assert!(wrong.unwrap_err().contains("one of combat, xp"));
    app.change_plugin_setting("P", "Pack", "sounds", serde_json::json!(false))
        .unwrap();
    assert!(
        harness
            .state()
            .tab()
            .plugin_text("Pack")
            .unwrap()
            .contains("sounds: Its sounds = false")
    );
    // In its tab, under it, while it is on.
    harness.state_mut().edit_profile("P");
    harness
        .state_mut()
        .show_profile_tab(crate::app::ProfileTab::Plugins);
    harness.run_steps(4);
    assert!(harness.query_all_by_label("Its sounds").count() > 0);
    assert!(harness.query_all_by_label("Mode").count() > 0);
    std::fs::remove_dir_all(profiles.official_dir().parent().unwrap()).unwrap();
}

/// A number of too many steps to list, and a text, are typed in the
/// plugin's tab, and taken on leaving the field, not at each key.
#[test]
fn many_steps_and_texts_are_typed_and_taken_on_leaving() {
    let profiles = temp("typed");
    let script = r#"
settings.define("most", {kind = "number", default = 500, min = 0, max = 1000, label = "Most"})
settings.define("greeting", {kind = "text", default = "", label = "Greeting"})
on("setting", "greeting", function(text) echo("greeting " .. text) end)
"#;
    let files = Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"Pack\"\ndefault_on = true\napi = 1\n".to_vec(),
        ),
        ("Pack.luau".to_owned(), script.as_bytes().to_vec()),
    ]);
    store::put(&profiles.official_dir(), "pack", &files).unwrap();
    profiles.save("P", &Profile::default()).unwrap();
    let mut harness = window(Some(profiles.clone()));
    assert!(
        harness
            .state_mut()
            .tab_mut()
            .select_profile(Some("P".into()))
    );
    harness.state_mut().edit_profile("P");
    harness
        .state_mut()
        .show_profile_tab(crate::app::ProfileTab::Plugins);
    harness.run_steps(4);
    for (label, text) in [("Most", "750"), ("Greeting", "hola")] {
        let field = harness.get_by_role_and_label(egui::accesskit::Role::TextInput, label);
        field.focus();
        harness.run_steps(1);
        // What is there, taken away first, as a player would.
        for _ in 0..3 {
            harness.key_press(egui::Key::Backspace);
        }
        harness.run_steps(1);
        harness
            .get_by_role_and_label(egui::accesskit::Role::TextInput, label)
            .type_text(text);
        harness.run_steps(1);
        harness.key_press(egui::Key::Tab);
        harness.run_steps(2);
    }
    let told = harness.state().tab().plugin_text("Pack").unwrap();
    assert!(
        told.contains("most: Most = 750.0") || told.contains("most: Most = 750"),
        "{told}"
    );
    assert!(told.contains("greeting: Greeting = \"hola\""), "{told}");
    let said = output_lines(harness.state_mut().tab_mut());
    assert_eq!(
        said.iter()
            .filter(|line| line.starts_with("greeting"))
            .count(),
        1,
        "{said:?}"
    );
    std::fs::remove_dir_all(profiles.official_dir().parent().unwrap()).unwrap();
}

/// What a session with no profile chose of its plugins goes into a profile
/// it is saved as, never into another it switches to.
#[test]
fn a_session_with_no_profile_keeps_its_choices_out_of_another() {
    let profiles = temp("switch");
    let files = Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"Pack\"\ndefault_on = true\napi = 1\n".to_vec(),
        ),
        ("Pack.luau".to_owned(), SCRIPT.as_bytes().to_vec()),
    ]);
    store::put(&profiles.official_dir(), "pack", &files).unwrap();
    profiles.save("Other", &Profile::default()).unwrap();
    let mut harness = window(Some(profiles.clone()));
    harness.run_steps(2);
    let app = harness.state_mut().tab_mut();
    app.change_plugin_setting("Pack", "mode", serde_json::json!("xp"))
        .unwrap();
    assert!(app.select_profile(Some("Other".into())));
    harness.run_steps(2);
    let kept = std::fs::read_to_string(profiles.plugins_data_path("Other")).unwrap_or_default();
    assert!(!kept.contains("xp"), "{kept}");
    std::fs::remove_dir_all(profiles.official_dir().parent().unwrap()).unwrap();
}

/// A secret is typed in the plugin's tab, its characters hidden; the
/// plugin has it, the AI sees only that it is set, and cannot change it.
#[test]
fn a_secret_is_typed_by_the_player_alone() {
    let profiles = temp("secret");
    let script = r#"
settings.define("token", {kind = "secret", label = "Token"})
on("setting", "token", function(token) echo("token has " .. #token) end)
"#;
    let files = Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"Pack\"\ndefault_on = true\napi = 1\n".to_vec(),
        ),
        ("Pack.luau".to_owned(), script.as_bytes().to_vec()),
    ]);
    store::put(&profiles.official_dir(), "pack", &files).unwrap();
    profiles.save("P", &Profile::default()).unwrap();
    let mut harness = window(Some(profiles.clone()));
    assert!(
        harness
            .state_mut()
            .tab_mut()
            .select_profile(Some("P".into()))
    );
    harness.state_mut().edit_profile("P");
    harness
        .state_mut()
        .show_profile_tab(crate::app::ProfileTab::Plugins);
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::accesskit::Role::PasswordInput, "Token")
        .focus();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::accesskit::Role::PasswordInput, "Token")
        .type_text("abcd");
    harness.run_steps(1);
    harness.key_press(egui::Key::Tab);
    harness.run_steps(2);
    let said = output_lines(harness.state_mut().tab_mut());
    assert!(said.iter().any(|line| line == "token has 4"), "{said:?}");
    let told = harness.state().tab().plugin_text("Pack").unwrap();
    assert!(
        told.contains("token: Token = set;") && !told.contains("abcd"),
        "{told}"
    );
    let kept = std::fs::read_to_string(profiles.plugins_data_path("P")).unwrap();
    assert!(!kept.contains("abcd"), "{kept}");
    std::fs::remove_dir_all(profiles.official_dir().parent().unwrap()).unwrap();
}

/// A secret given in a session with no profile lasts while it does, the
/// scripts run again too, and goes with it into a profile it is saved as.
#[test]
fn a_secret_lasts_the_session_and_goes_into_its_profile() {
    let profiles = temp("secret-session");
    let script = r#"
settings.define("token", {kind = "secret", label = "Token"})
echo("token=" .. settings.token)
"#;
    let files = Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"Pack\"\ndefault_on = true\napi = 1\n".to_vec(),
        ),
        ("Pack.luau".to_owned(), script.as_bytes().to_vec()),
    ]);
    store::put(&profiles.official_dir(), "pack", &files).unwrap();
    let mut harness = window(Some(profiles.clone()));
    harness.run_steps(2);
    let tab = harness.state_mut().tab_mut();
    tab.change_plugin_setting("Pack", "token", serde_json::json!("abc"))
        .unwrap();
    tab.restart_scripts();
    assert!(
        output_lines(tab).iter().any(|line| line == "token=abc"),
        "{:?}",
        output_lines(tab)
    );
    tab.save_as_profile("Q");
    harness.run_steps(2);
    let tab = harness.state_mut().tab_mut();
    tab.restart_scripts();
    let said = output_lines(tab);
    assert_eq!(
        said.iter()
            .rfind(|line| line.starts_with("token="))
            .map(String::as_str),
        Some("token=abc"),
        "{said:?}"
    );
    std::fs::remove_dir_all(profiles.official_dir().parent().unwrap()).unwrap();
}

/// What a plugin's script sets of its settings, a secret too, the other
/// sessions of the profile take.
#[test]
fn what_a_script_sets_reaches_every_session_of_the_profile() {
    let profiles = temp("shared");
    let script = r#"
settings.define("token", {kind = "secret", label = "Token"})
settings.define("mode", {kind = "choice", default = "a", label = "Mode",
    choices = {{value = "a", label = "A"}, {value = "b", label = "B"}}})
on("emit", "pack:set", function() settings.token = "abc"; settings.mode = "b" end)
on("setting", "token", function(token) echo("token=" .. token) end)
"#;
    let files = Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"Pack\"\ndefault_on = true\napi = 1\n".to_vec(),
        ),
        ("Pack.luau".to_owned(), script.as_bytes().to_vec()),
    ]);
    store::put(&profiles.official_dir(), "pack", &files).unwrap();
    profiles.save("P", &Profile::default()).unwrap();
    let mut harness = window(Some(profiles.clone()));
    assert!(
        harness
            .state_mut()
            .tab_mut()
            .select_profile(Some("P".into()))
    );
    harness.state_mut().open_session();
    assert!(
        harness
            .state_mut()
            .tab_mut()
            .select_profile(Some("P".into()))
    );
    harness.run_steps(2);
    harness.state_mut().tabs_mut()[0].run_luau(r#"emit("pack:set", true)"#);
    harness.run_steps(3);
    let other = &mut harness.state_mut().tabs_mut()[1];
    assert!(
        output_lines(other).iter().any(|line| line == "token=abc"),
        "{:?}",
        output_lines(other)
    );
    let told = other.plugin_text("Pack").unwrap();
    assert!(told.contains("mode: Mode = \"b\""), "{told}");
    std::fs::remove_dir_all(profiles.official_dir().parent().unwrap()).unwrap();
}
