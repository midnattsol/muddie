//! The open Muddie listening for what an AI asks through `muddie --mcp`:
//! on this computer only, to who has its key, which it leaves where only
//! the user can read it. What is asked is handed to the window, which does
//! it between frames, shown or not, and answers.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use serde_json::{Value, json};

/// The most one request may weigh: a script, or rules, with room to spare.
const MOST_ASKED: u64 = 4 * 1024 * 1024;

/// How many may be asking at once; more wait to be let in.
const MOST_ASKING: usize = 8;

/// How long one may take to say what it asks, all of it.
const SAYING: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

/// How long the window may take to answer.
const ANSWERING: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 60 });

/// One thing asked of the window, and where its answer goes.
pub struct Asked {
    pub tool: String,
    pub arguments: Value,
    pub answer: Sender<Result<String, String>>,
    /// When the one who asked stops waiting: after it, it is not done, as
    /// it would be done again when asked again.
    pub until: std::time::Instant,
}

/// Listening, while switched on.
pub struct Listening {
    pub asked: Receiver<Asked>,
    door: PathBuf,
    key: String,
    port: u16,
    on: Arc<AtomicBool>,
}

impl Listening {
    /// Starts listening, and leaves at `door` where and the key: `wake` is
    /// called as something is asked, for the window to take it.
    pub fn start(door: PathBuf, wake: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let port = listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .port();
        let mut bytes = [0u8; 24];
        getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
        let key: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        leave(&door, &json!({"port": port, "key": key}).to_string())?;
        let (tell, asked) = channel();
        let on = Arc::new(AtomicBool::new(true));
        let listening = Arc::clone(&on);
        let (wake, their_key) = (Arc::new(wake), key.clone());
        let asking = Arc::new(AtomicUsize::new(0));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if !listening.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(stream) = stream else {
                    continue;
                };
                // Too many at once: this one is let go, unanswered.
                if asking.fetch_add(1, Ordering::SeqCst) >= MOST_ASKING {
                    asking.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                let (tell, key, wake, asking) = (
                    tell.clone(),
                    their_key.clone(),
                    Arc::clone(&wake),
                    Arc::clone(&asking),
                );
                std::thread::spawn(move || {
                    answer(stream, &key, &tell, &*wake);
                    asking.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        Ok(Self {
            asked,
            door,
            key,
            port,
            on,
        })
    }
}

impl Drop for Listening {
    /// Stops listening, and takes the door away if it is still its own:
    /// another Muddie open may have left its own since.
    fn drop(&mut self) {
        self.on.store(false, Ordering::Relaxed);
        // The thread waiting for someone is woken, to see it is over.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        let ours = std::fs::read_to_string(&self.door)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .is_some_and(|door| door["key"].as_str() == Some(&self.key));
        if ours {
            let _ = std::fs::remove_file(&self.door);
        }
    }
}

/// Reads what one asks, no more than it may weigh, and answers it.
fn answer(mut stream: TcpStream, key: &str, tell: &Sender<Asked>, wake: &dyn Fn()) {
    let Some(line) = said_in_time(&mut stream) else {
        return;
    };
    let said = match take(&line, key, tell, wake) {
        Ok(text) => json!({"ok": true, "text": text}),
        Err(why) => json!({"ok": false, "text": why}),
    };
    let _ = writeln!(stream, "{said}");
}

/// The line one says, if all of it comes within the time one has to say it,
/// and weighs no more than a request may: else none, and it is let go.
fn said_in_time(stream: &mut TcpStream) -> Option<String> {
    let started = std::time::Instant::now();
    let mut said = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let left = SAYING.checked_sub(started.elapsed())?;
        stream
            .set_read_timeout(Some(left.max(Duration::from_millis(1))))
            .ok()?;
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        said.extend_from_slice(&chunk[..read]);
        if let Some(end) = said.iter().position(|byte| *byte == b'\n') {
            said.truncate(end + 1);
            return String::from_utf8(said).ok();
        }
        if said.len() as u64 > MOST_ASKED {
            return None;
        }
    }
}

/// What one line asked comes to: refused without the key, else what the
/// window answers.
fn take(line: &str, key: &str, tell: &Sender<Asked>, wake: &dyn Fn()) -> Result<String, String> {
    let asked: Value = serde_json::from_str(line).map_err(|_| "not understood".to_owned())?;
    if !same_key(asked["key"].as_str().unwrap_or_default(), key) {
        return Err("the key is not Muddie's".to_owned());
    }
    let (answer, answered) = channel();
    let tool = asked["tool"].as_str().unwrap_or_default().to_owned();
    (tell.send(Asked {
        tool,
        arguments: asked["arguments"].clone(),
        answer,
        until: std::time::Instant::now() + ANSWERING,
    }))
    .map_err(|_| "Muddie is closing".to_owned())?;
    wake();
    answered
        .recv_timeout(ANSWERING)
        .map_err(|_| "Muddie did not answer".to_owned())?
}

/// Whether `given` is the key, taking as long whatever of it is right.
fn same_key(given: &str, key: &str) -> bool {
    let (given, key) = (given.as_bytes(), key.as_bytes());
    let differ = (given.iter().zip(key)).fold(0u8, |differ, (one, other)| differ | (one ^ other));
    given.len() == key.len() && differ == 0
}

/// Leaves `text` at `door`, which only the user can read.
fn leave(door: &std::path::Path, text: &str) -> Result<(), String> {
    if let Some(folder) = door.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(door).map_err(|error| error.to_string())?;
    // Left before with other permissions, it is made the user's alone.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        (file.set_permissions(std::fs::Permissions::from_mode(0o600)))
            .map_err(|error| error.to_string())?;
    }
    file.write_all(text.as_bytes())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
