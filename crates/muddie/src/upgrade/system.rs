//! What each system needs to bring Muddie up to date: how it was installed
//! there, what is made ready of the file of the release, and how it is put
//! in place.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Installed, Ready};

/// How this Muddie was installed, if by the installer of its system: none
/// for one built or run from anywhere else.
pub fn installed() -> Option<Installed> {
    let program = std::env::current_exe().ok()?;
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    let system = if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        return None;
    };
    installed_at(&program, Path::new(&home), system)
}

/// How a Muddie at `program` was installed on `system`, for a user whose
/// folder is `home`: by install.sh in `~/.local/bin`; by the installer, in
/// a folder with its uninstaller; or as an app put in Applications, not
/// one opened from its disk image, or from where macOS moved it to run it
/// unmoved.
pub(super) fn installed_at(program: &Path, home: &Path, system: &str) -> Option<Installed> {
    match system {
        "linux" => (program == home.join(".local/bin/muddie")).then(|| Installed::Linux {
            program: program.to_owned(),
        }),
        "windows" => {
            let folder = program.parent()?;
            folder
                .join("unins000.exe")
                .is_file()
                .then(|| Installed::Windows {
                    folder: folder.to_owned(),
                })
        }
        "macos" => {
            let app = program.parent()?.parent()?.parent()?;
            let in_applications = (app.parent()).is_some_and(|folder| {
                folder == Path::new("/Applications") || folder == home.join("Applications")
            });
            let is_app = app.extension().is_some_and(|ending| ending == "app")
                && program.parent()?.ends_with("Contents/MacOS")
                && in_applications;
            is_app.then(|| Installed::Mac {
                app: app.to_owned(),
            })
        }
        _ => None,
    }
}

/// What PowerShell is given to wait for the Muddie of `process` to have
/// gone, then run the installer at `installer`, silently, for this user.
pub(super) fn installing_after(process: u32, installer: &Path) -> Vec<String> {
    // Within single quotes, PowerShell takes '' for one.
    let installer = installer.to_string_lossy().replace('\'', "''");
    let flags = "/VERYSILENT /SUPPRESSMSGBOXES /CURRENTUSER /NORESTART /CLOSEAPPLICATIONS";
    let script = format!(
        "Wait-Process -Id {process} -ErrorAction SilentlyContinue; & '{installer}' {flags}"
    );
    [
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ]
    .map(str::to_owned)
    .to_vec()
}

/// The app made ready beside the one installed, and the one put aside.
fn beside(app: &Path, ending: &str) -> PathBuf {
    let mut name = app.file_name().unwrap_or_default().to_owned();
    name.push(ending);
    app.with_file_name(name)
}

/// Runs `program`, saying what went wrong if it did.
fn run(program: &mut Command) -> Result<String, String> {
    let shown = format!("{program:?}");
    let done = program
        .output()
        .map_err(|error| format!("{shown}: {error}"))?;
    if done.status.success() {
        Ok(String::from_utf8_lossy(&done.stdout).into_owned())
    } else {
        Err(format!(
            "{shown}: {}",
            String::from_utf8_lossy(&done.stderr).trim()
        ))
    }
}

/// Whether the Muddie at `program` starts and says it is `version`.
fn answers(program: &Path, version: &str) -> Result<(), String> {
    let said = run(Command::new(program).arg("--version"))?;
    match said.lines().next() == Some(&format!("muddie {version}")) {
        true => Ok(()),
        false => Err(format!("the new Muddie said it is {}", said.trim())),
    }
}

/// Makes ready what puts `file`, the file of the release of `version`, in
/// place of `installed`: what puts it there.
pub(super) fn stage(
    installed: &Installed,
    file: &Path,
    work: &Path,
    version: &str,
) -> Result<PathBuf, String> {
    match installed {
        // Unpacked, and tried.
        Installed::Linux { .. } => {
            let unpacked = work.join("unpacked");
            std::fs::create_dir_all(&unpacked).map_err(|error| error.to_string())?;
            run(Command::new("tar")
                .arg("-xzf")
                .arg(file)
                .arg("-C")
                .arg(&unpacked))?;
            let folder = unpacked.join("muddie-linux-x86_64");
            answers(&folder.join("target/release/muddie"), version)?;
            Ok(folder.join("install.sh"))
        }
        // The installer is what is run.
        Installed::Windows { .. } => Ok(file.to_owned()),
        // The app of the image, copied beside the one installed, and tried.
        Installed::Mac { app } => {
            let mounted = work.join("image");
            std::fs::create_dir_all(&mounted).map_err(|error| error.to_string())?;
            run(Command::new("hdiutil")
                .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
                .arg(&mounted)
                .arg(file))?;
            let new = beside(app, ".new");
            let _ = std::fs::remove_dir_all(&new);
            let copied = run(Command::new("ditto")
                .arg(mounted.join("Muddie.app"))
                .arg(&new));
            let _ = run(Command::new("hdiutil").arg("detach").arg(&mounted));
            copied?;
            answers(&new.join("Contents/MacOS/muddie"), version)?;
            Ok(new)
        }
    }
}

/// Puts what was made ready in place of what is installed, as Muddie
/// leaves.
pub(super) fn put_in_place(ready: &Ready, installed: &Installed) -> Result<(), String> {
    match installed {
        // install.sh does all: the program, its entry in the menu, its icon.
        Installed::Linux { program } => {
            let prefix = program
                .parent()
                .and_then(Path::parent)
                .ok_or("no folder to install in")?;
            run(Command::new("sh")
                .arg(&ready.staged)
                .arg("--no-build")
                .env("PREFIX", prefix))
            .map(drop)
        }
        // The installer is left to run once this Muddie has gone, so that
        // none of its files is in use.
        Installed::Windows { .. } => Command::new("powershell")
            .args(installing_after(std::process::id(), &ready.staged))
            .spawn()
            .map(drop)
            .map_err(|error| error.to_string()),
        // The one there is put aside, and the new one put in its place; if
        // that fails, the one there was is put back.
        Installed::Mac { app } => {
            let old = beside(app, ".old");
            let _ = std::fs::remove_dir_all(&old);
            std::fs::rename(app, &old).map_err(|error| error.to_string())?;
            if let Err(error) = std::fs::rename(&ready.staged, app) {
                let _ = std::fs::rename(&old, app);
                return Err(error.to_string());
            }
            Ok(())
        }
    }
}

/// What was left of bringing it up to date: the app put aside.
pub(super) fn clear_left(installed: &Installed) {
    if let Installed::Mac { app } = installed {
        let _ = std::fs::remove_dir_all(beside(app, ".old"));
        let _ = std::fs::remove_dir_all(beside(app, ".new"));
    }
}
