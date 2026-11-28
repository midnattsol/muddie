//! Plugins that need others: switched on with them, and off with them.

use super::*;
use crate::plugins::{store, unpack::Files};

/// A plugin of `id`, saying `manifest` besides its name, that says its
/// name when it runs.
fn put(profiles: &Profiles, id: &str, manifest: &str) {
    let files = Files::from([
        (
            "plugin.toml".to_owned(),
            format!("name = \"{id}\"\napi = 1\n{manifest}").into_bytes(),
        ),
        (
            format!("{id}.luau"),
            format!("echo(\"{id} runs\")").into_bytes(),
        ),
    ]);
    store::put(&profiles.official_dir(), id, &files).unwrap();
}

#[test]
fn a_plugin_comes_with_what_it_needs_and_goes_with_it() {
    let dir = std::env::temp_dir().join(format!("muddie-depends-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let profiles = Profiles::at(dir.clone());
    put(&profiles, "base", "version = \"1.2.0\"\n");
    put(&profiles, "extra", "depends = [\"base\"]\n");
    put(&profiles, "lost", "depends = [\"nowhere\"]\n");
    profiles.save("P", &Profile::default()).unwrap();
    let mut harness = window(Some(profiles.clone()));
    let tab = harness.state_mut().tab_mut();
    assert!(tab.select_profile(Some("P".into())));
    let (base, extra, lost) = (
        tab.plugin("base").unwrap(),
        tab.plugin("extra").unwrap(),
        tab.plugin("lost").unwrap(),
    );
    tab.set_plugin(&extra, true);
    assert!(tab.plugin_on(&base) && tab.plugin_on(&extra));
    let said = output_lines(tab);
    let (base_ran, extra_ran) = (
        said.iter().position(|line| line == "base runs").unwrap(),
        said.iter().position(|line| line == "extra runs").unwrap(),
    );
    assert!(base_ran < extra_ran, "{said:?}");
    assert!(
        notes(tab)
            .iter()
            .any(|note| note.contains("base is on too")),
        "{:?}",
        notes(tab)
    );
    assert!(
        tab.plugins_listed().contains("Version 1.2.0"),
        "{}",
        tab.plugins_listed()
    );
    // Off, what needs it goes too.
    tab.set_plugin(&base, false);
    assert!(!tab.plugin_on(&base) && !tab.plugin_on(&extra));
    // One that needs what there is not is not switched on.
    tab.set_plugin(&lost, true);
    assert!(!tab.plugin_on(&lost));
    assert!(
        notes(tab).iter().any(|note| note.contains("nowhere")),
        "{:?}",
        notes(tab)
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// One that needs what cannot run is not switched on, nor what it needs;
/// a profile saved with one on and what it needs off has it on again.
#[test]
fn what_is_needed_must_run_and_is_put_right_on_loading() {
    let dir = std::env::temp_dir().join(format!("muddie-depends-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let profiles = Profiles::at(dir.clone());
    std::fs::create_dir_all(profiles.official_dir().join("old")).unwrap();
    let old = Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"old\"\napi = 99\n".to_vec(),
        ),
        ("old.luau".to_owned(), b"echo(1)".to_vec()),
    ]);
    store::put(&profiles.official_dir(), "old", &old).unwrap();
    put(&profiles, "needy", "depends = [\"old\"]\n");
    put(&profiles, "base", "");
    put(&profiles, "extra", "depends = [\"base\"]\n");
    let saved = Profile {
        plugins_on: vec!["extra".into()],
        ..Default::default()
    };
    profiles.save("P", &saved).unwrap();
    let mut harness = window(Some(profiles.clone()));
    let tab = harness.state_mut().tab_mut();
    assert!(tab.select_profile(Some("P".into())));
    let (base, needy, old) = (
        tab.plugin("base").unwrap(),
        tab.plugin("needy").unwrap(),
        tab.plugin("old").unwrap(),
    );
    assert!(tab.plugin_on(&base), "{:?}", notes(tab));
    assert!(output_lines(tab).iter().any(|line| line == "base runs"));
    tab.set_plugin(&needy, true);
    assert!(!tab.plugin_on(&needy) && !tab.plugin_on(&old));
    assert!(
        notes(tab).iter().any(|note| note.contains("cannot run")),
        "{:?}",
        notes(tab)
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// What a plugin needs runs before it, whatever their names.
#[test]
fn what_is_needed_runs_first() {
    let dir = std::env::temp_dir().join(format!("muddie-depends-order-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let profiles = Profiles::at(dir.clone());
    put(&profiles, "zeta", "");
    put(&profiles, "alpha", "depends = [\"zeta\"]\n");
    let saved = Profile {
        plugins_on: vec!["alpha".into(), "zeta".into()],
        ..Default::default()
    };
    profiles.save("P", &saved).unwrap();
    let mut harness = window(Some(profiles.clone()));
    let tab = harness.state_mut().tab_mut();
    assert!(tab.select_profile(Some("P".into())));
    tab.restart_scripts();
    let said = output_lines(tab);
    let at = |name: &str| said.iter().rposition(|line| line == name).unwrap();
    assert!(at("zeta runs") < at("alpha runs"), "{said:?}");
    let _ = std::fs::remove_dir_all(dir);
}
