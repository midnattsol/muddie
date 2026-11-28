//! A plugin's modules: in its lib, required, never run by themselves.

use super::*;
use crate::plugins::{store, unpack::Files};

fn temp(name: &str) -> Profiles {
    let dir = std::env::temp_dir().join(format!("muddie-modules-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Profiles::at(dir)
}

fn pack(code: &str) -> Files {
    Files::from([
        (
            "plugin.toml".to_owned(),
            b"name = \"Pack\"\ndefault_on = true\napi = 1\n".to_vec(),
        ),
        ("Pack.luau".to_owned(), code.as_bytes().to_vec()),
    ])
}

fn keep(profiles: &Profiles, id: &str, files: &Files) {
    store::put(&profiles.official_dir(), id, files).unwrap();
}

fn playing(profiles: &Profiles) -> Harness<'static, App> {
    profiles.save("P", &Profile::default()).unwrap();
    let mut harness = window(Some(profiles.clone()));
    let app = harness.state_mut().tab_mut();
    assert!(app.select_profile(Some("P".into())));
    harness
}

/// A plugin's modules, in its lib, are installed with it and found by
/// require, and never run as scripts of their own.
#[test]
fn a_plugins_modules_in_lib_are_required_not_run() {
    let profiles = temp("lib");
    let mut files = pack("echo(require('helpers').said)");
    files.insert(
        "lib/helpers.luau".into(),
        b"echo('run as a script') return {said = 'helped'}".to_vec(),
    );
    keep(&profiles, "pack", &files);
    let mut harness = playing(&profiles);
    harness.run_steps(2);
    let module = profiles.scripts_dir("P").join("Pack/lib/helpers.luau");
    assert!(module.is_file());
    let app = harness.state_mut().tab_mut();
    assert!(!app.scripts.is_loaded(&module));
    let shown = output_lines(app).join("\n");
    // It runs only as often as it is required.
    let (helped, ran) = (
        shown.matches("helped").count(),
        shown.matches("run as a script").count(),
    );
    assert!(helped > 0 && ran == helped, "{shown}");
    std::fs::remove_dir_all(profiles.official_dir().parent().unwrap()).unwrap();
}
