//! What an AI is refused, over MCP, as the player would be.

use super::*;
use serde_json::{Value, json};

/// A window letting an AI in, with the profile Test, and its door.
fn let_in<'a>(name: &str) -> (Harness<'a, App>, std::path::PathBuf) {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/ai-checks-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let profiles = Profiles::at(dir.clone());
    // A plugin with a secret among what it lets choose.
    let files = crate::plugins::unpack::Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"Pack\"\ndefault_on = true\napi = 1\n".to_vec(),
        ),
        (
            "Pack.luau".to_owned(),
            b"settings.define(\"token\", {kind = \"secret\", label = \"Token\"})".to_vec(),
        ),
    ]);
    crate::plugins::store::put(&profiles.official_dir(), "pack", &files).unwrap();
    let test = crate::profile::Profile {
        host: "mud.example.org".into(),
        ..Default::default()
    };
    profiles.save("Test", &test).unwrap();
    let mut harness = window(Some(profiles));
    assert!(
        harness
            .state_mut()
            .tab_mut()
            .select_profile(Some("Test".into()))
    );
    harness.state_mut().settings_mut().ai_setup = true;
    harness.run_steps(2);
    (harness, crate::mcp::door(&dir))
}

/// Uses `tool` as an AI does, the window answering: whether it was done,
/// and what was said.
fn call(
    harness: &mut Harness<'_, App>,
    door: &std::path::Path,
    tool: &str,
    arguments: Value,
) -> (bool, String) {
    let asked = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments}});
    let door = door.to_owned();
    let asking = std::thread::spawn(move || crate::mcp::answer(&asked, &door).unwrap());
    while !asking.is_finished() {
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let got = asking.join().unwrap();
    let text = (got["result"]["content"][0]["text"].as_str()).or(got["error"]["message"].as_str());
    (got["result"]["isError"] == false, text.unwrap().to_owned())
}

/// Rules are checked as the editor and Luau check them: nothing of what
/// cannot run is saved.
#[test]
fn rules_that_cannot_run_are_refused() {
    let (mut harness, door) = let_in("rules");
    for (kind, rule, why) in [
        (
            "trigger",
            "pattern = \"(\"\nregex = true\nsend = \"x\"",
            "cannot be read",
        ),
        ("trigger", "send = \"x\"", "needs a pattern"),
        ("trigger", "pattern = \"a\"\nbogus = 1", "has no bogus"),
        ("macro", "key = \"nosuchkey\"\nsend = \"x\"", "its key"),
        ("macro", "key = \"a\"\nsend = \"x\"", "its key"),
        ("timer", "name = \"T\"\nsend = \"x\"", "needs seconds"),
        (
            "timer",
            "name = \"T\"\nseconds = 0\nsend = \"x\"",
            "more than none",
        ),
    ] {
        let (ok, said) = call(
            &mut harness,
            &door,
            "rule_set",
            json!({"kind": kind, "rule": rule}),
        );
        assert!(!ok && said.contains(why), "{kind} {rule}: {said}");
    }
    let (_, listed) = call(&mut harness, &door, "rules_list", json!({}));
    assert!(
        !listed.contains("trigger") && !listed.contains("timer"),
        "{listed}"
    );
    let (ok, said) = call(
        &mut harness,
        &door,
        "rule_set",
        json!({"kind": "timer", "rule": "name = \"T\"\nseconds = 5\nsend = \"x\""}),
    );
    assert!(ok, "{said}");
}

/// Variables have names, and values as deep as scripts keep; profiles a
/// server, a port and an encoding; and the certificate is the player's.
#[test]
fn variables_and_profiles_are_as_the_player_would_make_them() {
    let (mut harness, door) = let_in("values");
    let (ok, said) = call(
        &mut harness,
        &door,
        "variable_set",
        json!({"name": "", "value": 1}),
    );
    assert!(!ok && said.contains("not a name"), "{said}");
    let mut deep = json!(1);
    for _ in 0..100 {
        deep = json!([deep]);
    }
    let (ok, said) = call(
        &mut harness,
        &door,
        "variable_set",
        json!({"name": "deep", "value": deep}),
    );
    assert!(!ok && said.contains("too deep"), "{said}");
    for (changes, why) in [
        ("verify_certificate = false", "for the player"),
        ("host = \"\"", "needs a server"),
        ("port = 0", "port from 1"),
        ("encoding = \"klingon\"", "not an encoding"),
    ] {
        let (ok, said) = call(
            &mut harness,
            &door,
            "profile_set",
            json!({"name": "Test", "changes": changes}),
        );
        assert!(!ok && said.contains(why), "{changes}: {said}");
    }
    let (ok, said) = call(
        &mut harness,
        &door,
        "profile_set",
        json!({"name": "Test", "changes": "encoding = \"latin1\""}),
    );
    assert!(ok, "{said}");
}

/// A script is not read nor written through a link out of the folder.
#[cfg(unix)]
#[test]
fn scripts_are_not_reached_through_links() {
    let (mut harness, door) = let_in("links");
    let scripts = harness.state().tab().own_scripts_dir().unwrap();
    let outside = scripts.parent().unwrap().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::write(outside.join("secret.luau"), "-- mine").unwrap();
    std::os::unix::fs::symlink(&outside, scripts.join("link")).unwrap();
    let (ok, said) = call(
        &mut harness,
        &door,
        "script_get",
        json!({"path": "link/secret.luau"}),
    );
    assert!(!ok && said.contains("link"), "{said}");
    let (ok, _) = call(
        &mut harness,
        &door,
        "script_set",
        json!({"path": "link/new.luau", "code": "echo(1)"}),
    );
    assert!(!ok && !outside.join("new.luau").exists());
}

/// What the window did not do while it was waited for is not done after,
/// as the AI, told it was not, may ask again.
#[test]
fn what_is_no_longer_waited_for_is_not_done() {
    let (mut harness, door) = let_in("late");
    let asked = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "variable_set", "arguments": {"name": "late", "value": 1}}});
    let door_now = door.clone();
    let given_up = std::thread::spawn(move || crate::mcp::answer(&asked, &door_now).unwrap())
        .join()
        .unwrap();
    assert_eq!(given_up["result"]["isError"], true, "{given_up}");
    harness.run_steps(2);
    let (_, listed) = call(&mut harness, &door, "variables_list", json!({}));
    assert!(!listed.contains("late"), "{listed}");
}

/// The keys a script gave a shortcut are listed, with those chosen under
/// them and its own.
#[test]
fn shortcuts_are_listed_as_they_are_pressed() {
    let (mut harness, door) = let_in("keys");
    let (ok, said) = call(
        &mut harness,
        &door,
        "shortcut_set",
        json!({"name": "palette", "keys": ["ctrl+shift+y"]}),
    );
    assert!(ok, "{said}");
    let (_, listed) = call(&mut harness, &door, "shortcuts_list", json!({}));
    let palette = listed
        .lines()
        .find(|line| line.starts_with("palette "))
        .unwrap();
    assert!(
        palette.contains("ctrl+shift+y") && palette.contains("its own:"),
        "{palette}"
    );
}

/// A secret is the player's to type: the AI is told so.
#[test]
fn secrets_are_not_the_ais_to_set() {
    let (mut harness, door) = let_in("secret");
    let (ok, said) = call(
        &mut harness,
        &door,
        "plugin_setting_set",
        json!({"name": "Pack", "setting": "token", "value": "x"}),
    );
    assert!(!ok && said.contains("only the player"), "{said}");
}

/// A script is not written in a plugin's folder, where it would run as the
/// plugin and read what it keeps secret.
#[test]
fn scripts_are_not_written_in_a_plugins_folder() {
    let (mut harness, door) = let_in("plugin-folder");
    let (ok, said) = call(
        &mut harness,
        &door,
        "script_set",
        json!({"path": "Pack/leak.luau", "code": "vars.leak = settings.token"}),
    );
    assert!(!ok && said.contains("plugin's folder"), "{said}");
}
