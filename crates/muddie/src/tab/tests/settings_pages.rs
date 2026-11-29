//! The pages of the settings of their own: the AI's, and the updates'.

use super::*;
use egui::accesskit::Role;

/// A newer Muddie out is offered once, read aloud, and with a key got
/// ready, to be put in place on leaving; the time after, it is said.
#[test]
fn a_newer_muddie_is_offered_got_ready_and_said() {
    use crate::upgrade::Installed;
    let mut harness = window(None);
    harness.state_mut().tab_mut().voice.force_voice();
    let installer = b"an installer".to_vec();
    let name = "muddie-windows-x86_64-setup.exe";
    let sums = format!("{}  {name}\n", {
        use sha2::Digest;
        sha2::Sha256::digest(&installer)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    });
    let server = crate::upgrade::serve(std::collections::BTreeMap::from([
        (format!("/v9.9.9/{name}"), installer),
        ("/v9.9.9/SHA256SUMS".to_owned(), sums.into_bytes()),
    ]));
    let work = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/journey-upgrade/update");
    let _ = std::fs::remove_dir_all(work.parent().unwrap());
    {
        let upgrades = harness.state_mut().upgrades_for_tests();
        upgrades.installed = Some(Installed::Windows {
            folder: "C:/Muddie".into(),
        });
        upgrades.work = Some(work.clone());
        upgrades.source.downloads = server;
    }
    harness.state_mut().offer_upgrade_for_tests("9.9.9");
    harness.run_steps(3);
    let said = harness.state().tab().voice.said.join(" | ");
    assert!(said.contains("Muddie 9.9.9 is out."), "{said}");
    // In the corner, with its two buttons, named.
    harness.get_by_role_and_label(Role::Button, "Not now");
    harness
        .get_by_role_and_label(Role::Button, "Bring up to date")
        .click();
    harness.run_steps(2);
    let waited = Instant::now();
    while harness.state_mut().upgrades_for_tests().ready.is_none()
        && waited.elapsed() < Duration::from_secs(10)
    {
        std::thread::sleep(Duration::from_millis(20));
        harness.run_steps(1);
    }
    let ready = harness
        .state_mut()
        .upgrades_for_tests()
        .ready
        .clone()
        .unwrap();
    assert_eq!(ready.version, "9.9.9");
    assert!(harness.state_mut().upgrades_for_tests().offered.is_none());
    let said = harness.state().tab().voice.said.join(" | ");
    assert!(said.contains("Muddie 9.9.9 is ready"), "{said}");
    // Put in place and started again: said once.
    std::fs::write(
        work.with_extension("done"),
        crate::plugins::version::CURRENT,
    )
    .unwrap();
    harness.state_mut().say_brought_up_for_tests();
    harness.run_steps(2);
    let said = harness.state().tab().voice.said.join(" | ");
    let _ = std::fs::remove_dir_all(work.parent().unwrap());
    assert!(
        said.contains(&format!(
            "Muddie brought up to date: {}.",
            crate::plugins::version::CURRENT
        )),
        "{said}"
    );
}

/// The AI's page: what it may do, seen while it may do nothing but not to
/// be changed; how to tell an application of Muddie; and a new key, which
/// leaves out who had the old.
#[test]
fn the_ais_page_lets_in_tells_how_and_changes_the_key() {
    let dir =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/settings-ai-page");
    let _ = std::fs::remove_dir_all(&dir);
    let mut harness = window(Some(Profiles::at(dir.clone())));
    harness.state_mut().tab_mut().voice.force_voice();
    harness.state_mut().open_settings(crate::app::Section::Ai);
    harness.run_steps(3);
    let plugins = || "Let it write plugins";
    assert!(
        (harness.get_by_role_and_label(Role::Switch, plugins()))
            .accesskit_node()
            .is_disabled()
    );
    // Two ways to tell an application of it, each to copy.
    harness.get_by_role_and_label(Role::Button, "Copy the command for Claude Code");
    harness.get_by_role_and_label(
        Role::Button,
        "Copy the server for Claude Desktop and others",
    );
    harness
        .get_by_role_and_label(Role::Switch, "Let an AI set up Muddie")
        .click();
    harness.run_steps(3);
    let switch = harness.get_by_role_and_label(Role::Switch, plugins());
    assert!(!switch.accesskit_node().is_disabled());
    switch.click();
    harness.run_steps(2);
    assert!(harness.state().settings().ai_writes_plugins);
    let door = crate::mcp::door(&dir);
    let key = || std::fs::read_to_string(&door).unwrap();
    let before = key();
    harness
        .get_by_role_and_label(Role::Button, "Change the key")
        .click_accesskit();
    harness.run_steps(3);
    assert_ne!(key(), before);
    let said = harness.state().tab().voice.said.join(" | ");
    assert!(said.contains("A new key"), "{said}");
}

/// The updates' page says which Muddie this is, and looks for a newer one
/// when asked, saying so even when there is none.
#[test]
fn the_updates_page_looks_now_and_says_what_it_found() {
    use crate::upgrade::Installed;
    let mut harness = window(None);
    harness.state_mut().tab_mut().voice.force_voice();
    let latest = format!(
        "{{\"tag_name\": \"v{}\"}}",
        crate::plugins::version::CURRENT
    );
    let server = crate::upgrade::serve(std::collections::BTreeMap::from([(
        "/latest".to_owned(),
        latest.into_bytes(),
    )]));
    {
        let upgrades = harness.state_mut().upgrades_for_tests();
        upgrades.installed = Some(Installed::Windows {
            folder: "C:/Muddie".into(),
        });
        upgrades.source.latest = format!("{server}/latest");
    }
    harness
        .state_mut()
        .open_settings(crate::app::Section::Updates);
    harness.run_steps(3);
    let this = format!("This is Muddie {}.", crate::plugins::version::CURRENT);
    let look = harness.get_by_role_and_label(Role::Button, "Look for a new version now");
    assert_eq!(look.accesskit_node().description(), Some(this));
    harness
        .get_by_role_and_label(Role::Button, "Look for a new version now")
        .click();
    let waited = std::time::Instant::now();
    let newest = format!("Muddie {} is the newest.", crate::plugins::version::CURRENT);
    while !harness.state().tab().voice.said.join(" ").contains(&newest)
        && waited.elapsed() < Duration::from_secs(10)
    {
        std::thread::sleep(Duration::from_millis(20));
        harness.run_steps(1);
    }
    let said = harness.state().tab().voice.said.join(" | ");
    assert!(said.contains(&newest), "{said}");
}
