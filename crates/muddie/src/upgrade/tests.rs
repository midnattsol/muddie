use std::collections::BTreeMap;

use super::*;
use crate::upgrade::serve;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("muddie-upgrade-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_version_of_a_release_published() {
    let release = |tag: &str, draft: bool| {
        format!(r#"{{"tag_name": "{tag}", "draft": {draft}, "prerelease": false}}"#)
    };
    assert_eq!(
        version_of(&release("v0.7.5", false)).as_deref(),
        Some("0.7.5")
    );
    assert_eq!(
        version_of(&release("0.8.0", false)).as_deref(),
        Some("0.8.0")
    );
    assert_eq!(version_of(&release("v0.7.5", true)), None);
    assert_eq!(version_of(&release("nightly", false)), None);
    assert_eq!(version_of("not json"), None);
}

#[test]
fn the_sum_of_a_file_is_found_as_sha256sum_writes_them() {
    let sums = format!(
        "{}  muddie-linux-x86_64.tar.gz\n{} *muddie-windows-x86_64-setup.exe\n",
        sum(b"linux"),
        sum(b"windows")
    );
    assert_eq!(
        sum_of(&sums, "muddie-windows-x86_64-setup.exe"),
        Some(sum(b"windows").as_str())
    );
    assert_eq!(sum_of(&sums, "muddie-macos-aarch64.dmg"), None);
    assert_eq!(
        sum(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn a_muddie_is_brought_up_to_date_only_as_its_system_installed_it() {
    let home = temp("home");
    let linux = home.join(".local/bin/muddie");
    assert_eq!(
        system::installed_at(&linux, &home, "linux"),
        Some(Installed::Linux {
            program: linux.clone()
        })
    );
    // Built, it is left as it is.
    let built = home.join("code/muddie/target/release/muddie");
    assert_eq!(system::installed_at(&built, &home, "linux"), None);
    // On Windows, where its installer put it, with its uninstaller.
    let folder = home.join("AppData/Local/Programs/Muddie");
    std::fs::create_dir_all(&folder).unwrap();
    let exe = folder.join("muddie.exe");
    assert_eq!(system::installed_at(&exe, &home, "windows"), None);
    std::fs::write(folder.join("unins000.exe"), "").unwrap();
    assert_eq!(
        system::installed_at(&exe, &home, "windows"),
        Some(Installed::Windows { folder })
    );
    // On a Mac, as an app.
    let app = PathBuf::from("/Applications/Muddie.app");
    let program = app.join("Contents/MacOS/muddie");
    assert_eq!(
        system::installed_at(&program, &home, "macos"),
        Some(Installed::Mac { app })
    );
    assert_eq!(system::installed_at(&built, &home, "macos"), None);
    // Opened from its disk image, or where macOS moved it to run it, it
    // is not installed: bringing it up to date there could only fail.
    for elsewhere in [
        "/Volumes/Muddie/Muddie.app/Contents/MacOS/muddie",
        "/private/var/folders/x/T/AppTranslocation/1A2B/d/Muddie.app/Contents/MacOS/muddie",
    ] {
        assert_eq!(
            system::installed_at(Path::new(elsewhere), &home, "macos"),
            None
        );
    }
    let own = home.join("Applications/Muddie.app");
    assert_eq!(
        system::installed_at(&own.join("Contents/MacOS/muddie"), &home, "macos"),
        Some(Installed::Mac { app: own })
    );
    let _ = std::fs::remove_dir_all(&home);
}

/// On Windows, the installer runs once this Muddie has gone, whatever its
/// folder is called.
#[test]
fn the_windows_installer_waits_for_muddie_to_go() {
    let args = system::installing_after(4242, Path::new(r"C:\Users\Ana O'Neil\muddie-setup.exe"));
    let script = args.last().unwrap();
    assert!(script.starts_with("Wait-Process -Id 4242 "), "{script}");
    assert!(
        script.contains(r"& 'C:\Users\Ana O''Neil\muddie-setup.exe' /VERYSILENT"),
        "{script}"
    );
    assert!(args.contains(&"-NonInteractive".to_owned()));
}

#[test]
fn what_is_fetched_is_kept_only_if_it_is_as_published() {
    let installer = b"an installer".to_vec();
    let name = "muddie-windows-x86_64-setup.exe";
    let files = |sums: String| {
        BTreeMap::from([
            (format!("/v0.9.0/{name}"), installer.clone()),
            ("/v0.9.0/SHA256SUMS".to_owned(), sums.into_bytes()),
        ])
    };
    let installed = Installed::Windows {
        folder: PathBuf::from("C:/Muddie"),
    };
    let work = temp("fetched");
    let good = serve(files(format!("{}  {name}\n", sum(&installer))));
    let ready = prepare(&good, "0.9.0", &installed, &work).unwrap();
    assert_eq!(ready.version, "0.9.0");
    assert_eq!(std::fs::read(&ready.staged).unwrap(), installer);
    // Another file than the one published is not kept, nor anything else.
    let bad = serve(files(format!("{}  {name}\n", sum(b"another"))));
    let _ = std::fs::remove_dir_all(&work);
    let refused = prepare(&bad, "0.9.0", &installed, &work).unwrap_err();
    assert!(refused.contains("not as published"), "{refused}");
    assert!(!work.exists());
    // Nor one with no sum.
    let none = serve(files(String::new()));
    assert!(prepare(&none, "0.9.0", &installed, &work).is_err());
}

#[test]
fn being_brought_up_is_said_once_and_only_if_it_took() {
    let work = temp("said").join("update");
    std::fs::create_dir_all(&work).unwrap();
    let current = crate::plugins::version::CURRENT;
    std::fs::write(note_path(&work), current).unwrap();
    assert_eq!(just_brought_up(&work, None).as_deref(), Some(current));
    assert!(!work.exists());
    assert_eq!(just_brought_up(&work, None), None);
    // Noted, but this is not it: the installer did not take.
    std::fs::write(note_path(&work), "99.0.0").unwrap();
    assert_eq!(just_brought_up(&work, None), None);
}

/// The archive of a release for Linux, with a Muddie that says it is
/// `version` and an install.sh that notes where it was asked to install.
#[cfg(target_os = "linux")]
fn linux_release(dir: &Path, version: &str) -> Vec<u8> {
    let folder = dir.join("muddie-linux-x86_64");
    std::fs::create_dir_all(folder.join("target/release")).unwrap();
    let program = folder.join("target/release/muddie");
    std::fs::write(&program, format!("#!/bin/sh\necho 'muddie {version}'\n")).unwrap();
    std::fs::write(
        folder.join("install.sh"),
        "#!/bin/sh\necho \"$PREFIX $1\" > \"$PREFIX/installed\"\n",
    )
    .unwrap();
    let executable = |path: &Path| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    executable(&program);
    let archive = dir.join("release.tar.gz");
    let made = std::process::Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(dir)
        .arg("muddie-linux-x86_64")
        .status()
        .unwrap();
    assert!(made.success());
    std::fs::read(archive).unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn on_linux_the_release_is_tried_then_installed_by_its_install_sh() {
    let dir = temp("linux");
    let home = dir.join("home");
    let program = home.join(".local/bin/muddie");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    let installed = Installed::Linux {
        program: program.clone(),
    };
    let archive = linux_release(&dir.join("made"), "0.9.0");
    let name = "muddie-linux-x86_64.tar.gz";
    let server = serve(BTreeMap::from([
        (format!("/v0.9.0/{name}"), archive.clone()),
        (
            "/v0.9.0/SHA256SUMS".to_owned(),
            format!("{}  {name}\n", sum(&archive)).into_bytes(),
        ),
    ]));
    let work = dir.join("work");
    let ready = prepare(&server, "0.9.0", &installed, &work).unwrap();
    assert!(ready.staged.ends_with("muddie-linux-x86_64/install.sh"));
    apply(&ready, &installed, &work).unwrap();
    let local = home.join(".local");
    assert_eq!(
        std::fs::read_to_string(local.join("installed"))
            .unwrap()
            .trim(),
        format!("{} --no-build", local.display())
    );
    // A release that says it is another version is not put in place.
    let other = linux_release(&dir.join("other"), "0.8.0");
    let server = serve(BTreeMap::from([
        (format!("/v0.9.0/{name}"), other.clone()),
        (
            "/v0.9.0/SHA256SUMS".to_owned(),
            format!("{}  {name}\n", sum(&other)).into_bytes(),
        ),
    ]));
    let refused = prepare(&server, "0.9.0", &installed, &work).unwrap_err();
    assert!(refused.contains("0.8.0"), "{refused}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An app, as in the disk image, whose program says it is `version`.
#[cfg(target_os = "macos")]
fn mac_app(app: &Path, version: &str) {
    use std::os::unix::fs::PermissionsExt;
    let program = app.join("Contents/MacOS/muddie");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, format!("#!/bin/sh\necho 'muddie {version}'\n")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn on_a_mac_the_app_of_the_image_takes_the_place_of_this_one() {
    let dir = temp("mac");
    mac_app(&dir.join("image/Muddie.app"), "0.9.0");
    let image = dir.join("release.dmg");
    let made = std::process::Command::new("hdiutil")
        .args([
            "create",
            "-quiet",
            "-volname",
            "Muddie",
            "-format",
            "UDZO",
            "-srcfolder",
        ])
        .arg(dir.join("image"))
        .arg(&image)
        .status()
        .unwrap();
    assert!(made.success());
    let app = dir.join("Applications/Muddie.app");
    mac_app(&app, "0.1.0");
    let installed = Installed::Mac { app: app.clone() };
    let work = dir.join("work");
    let staged = system::stage(&installed, &image, &work, "0.9.0").unwrap();
    assert!(staged.ends_with("Muddie.app.new"));
    let ready = Ready {
        version: "0.9.0".to_owned(),
        staged,
    };
    system::put_in_place(&ready, &installed).unwrap();
    let said = std::process::Command::new(app.join("Contents/MacOS/muddie"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&said.stdout).trim(), "muddie 0.9.0");
    system::clear_left(&installed);
    assert!(!dir.join("Applications/Muddie.app.old").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
