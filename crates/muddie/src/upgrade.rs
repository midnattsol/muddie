//! Muddie brought up to date by itself, from the releases it is published
//! in: on starting it looks whether there is a newer one; asked to, it gets
//! it ready, and puts it in place on leaving, with the same installer that
//! installed it on each system:
//!
//!   Linux     install.sh, in the archive of the release, in ~/.local
//!   Windows   the installer of the release, with no questions
//!   macOS     the app of the disk image, in place of this one
//!
//! Only a Muddie installed that way is brought up to date: one built, or
//! run from anywhere else, is left as it is. What is fetched is checked
//! against the sums published with it, and the new one tried, where it can
//! be, before anything is changed.

use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

mod system;

pub use system::installed;

/// Where the latest release is told of.
pub const LATEST: &str = "https://api.github.com/repos/midnattsol/muddie/releases/latest";
/// Where the files of each release are, by its tag.
pub const DOWNLOADS: &str = "https://github.com/midnattsol/muddie/releases/download";

/// The largest file fetched: an installer.
const LARGEST: u64 = 200 * 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(300);

/// How this Muddie was installed, which is how it is brought up to date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installed {
    /// By install.sh, as the program in `~/.local/bin`.
    Linux { program: PathBuf },
    /// By the installer, in the folder it chose for the user.
    Windows { folder: PathBuf },
    /// As an app, from the disk image.
    Mac { app: PathBuf },
}

impl Installed {
    /// The file of the release it is brought up to date from.
    pub fn file(&self) -> &'static str {
        match self {
            Installed::Linux { .. } => "muddie-linux-x86_64.tar.gz",
            Installed::Windows { .. } => "muddie-windows-x86_64-setup.exe",
            Installed::Mac { .. } => "muddie-macos-aarch64.dmg",
        }
    }
}

/// A newer Muddie, got ready to be put in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready {
    pub version: String,
    /// What puts it in place: install.sh in the folder unpacked, the
    /// installer, or the app beside this one.
    pub staged: PathBuf,
}

/// The version a release says it is, if it is one published: `v0.7.5`
/// in the text the latest release is told of in.
pub fn version_of(latest: &str) -> Option<String> {
    let release: serde_json::Value = serde_json::from_str(latest).ok()?;
    if release["draft"].as_bool() == Some(true) || release["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let tag = release["tag_name"].as_str()?.trim();
    let version = tag.strip_prefix('v').unwrap_or(tag);
    crate::plugins::version::is_newer(version, "0.0.0").then(|| version.to_owned())
}

/// The newest Muddie published, if it is newer than this one: asked of
/// `latest`, away from the window.
pub fn newer(latest: &str) -> Result<Option<String>, String> {
    let fetched = crate::webfetch::get(latest, None, 1024 * 1024, Duration::from_secs(20))?;
    let text = (fetched.map(|(bytes, _)| bytes))
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default();
    Ok(version_of(&text).filter(|version| {
        crate::plugins::version::is_newer(version, crate::plugins::version::CURRENT)
    }))
}

/// The sum `sums`, as `sha256sum` writes them, gives the file `name`.
fn sum_of<'a>(sums: &'a str, name: &str) -> Option<&'a str> {
    sums.lines().find_map(|line| {
        let (sum, file) = line.split_once(char::is_whitespace)?;
        (file.trim().trim_start_matches('*') == name).then_some(sum.trim())
    })
}

/// The sum of `bytes`, as `sha256sum` writes it.
fn sum(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Gets `version` ready to be put in place of `installed`: its file, from
/// the release at `downloads`, checked against the sums published with it,
/// and made ready as each system needs, in `work`. Away from the window.
pub fn prepare(
    downloads: &str,
    version: &str,
    installed: &Installed,
    work: &Path,
) -> Result<Ready, String> {
    let release = format!("{}/v{version}", downloads.trim_end_matches('/'));
    let fetch = |name: &str| -> Result<Vec<u8>, String> {
        let got = crate::webfetch::get(&format!("{release}/{name}"), None, LARGEST, PATIENCE)?;
        got.map(|(bytes, _)| bytes)
            .ok_or_else(|| format!("{name} did not come"))
    };
    let file = installed.file();
    let sums = String::from_utf8(fetch("SHA256SUMS")?).map_err(|error| error.to_string())?;
    let wanted = sum_of(&sums, file).ok_or_else(|| format!("{file} has no sum"))?;
    let bytes = fetch(file)?;
    if !sum(&bytes).eq_ignore_ascii_case(wanted) {
        return Err(format!("{file} is not as published"));
    }
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work).map_err(|error| error.to_string())?;
    let path = work.join(file);
    crate::whole::write(&path, &bytes).map_err(|error| error.to_string())?;
    let staged = system::stage(installed, &path, work, version)?;
    Ok(Ready {
        version: version.to_owned(),
        staged,
    })
}

/// What is noted while Muddie is put in place, to say so once it starts.
fn note_path(work: &Path) -> PathBuf {
    work.with_extension("done")
}

/// Puts `ready` in place of `installed`, as Muddie leaves, and notes it.
pub fn apply(ready: &Ready, installed: &Installed, work: &Path) -> Result<(), String> {
    let _ = crate::whole::write(&note_path(work), &ready.version);
    system::put_in_place(ready, installed)
}

/// The version Muddie was brought up to, if it was on leaving last and
/// this is it: said once, and what was left of it cleared.
pub fn just_brought_up(work: &Path, installed: Option<&Installed>) -> Option<String> {
    let note = note_path(work);
    let version = std::fs::read_to_string(&note).ok()?;
    let _ = std::fs::remove_file(&note);
    let _ = std::fs::remove_dir_all(work);
    if let Some(installed) = installed {
        system::clear_left(installed);
    }
    (version.trim() == crate::plugins::version::CURRENT).then(|| version.trim().to_owned())
}

/// Where a newer Muddie is got ready.
pub fn work_dir() -> Option<PathBuf> {
    use crate::profile::{UserDir, user_dir};
    Some(user_dir(UserDir::Cache)?.join("update"))
}

#[cfg(test)]
mod serving {
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A release on a server of this machine: each file by its path, served
    /// until the test ends. Its address.
    pub fn serve(files: BTreeMap<String, Vec<u8>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let mut asked = [0u8; 4096];
                let read = stream.read(&mut asked).unwrap_or(0);
                let asked = String::from_utf8_lossy(&asked[..read]);
                let path = asked.split_whitespace().nth(1).unwrap_or("").to_owned();
                let reply = match files.get(&path) {
                    Some(body) => {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        [head.into_bytes(), body.clone()].concat()
                    }
                    None => {
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_vec()
                    }
                };
                let _ = stream.write_all(&reply);
            }
        });
        address
    }
}

#[cfg(test)]
pub use serving::serve;

#[cfg(test)]
mod tests;
