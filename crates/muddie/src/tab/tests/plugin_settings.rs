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
