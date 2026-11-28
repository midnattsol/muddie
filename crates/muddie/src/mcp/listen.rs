//! The open Muddie listening for what an AI asks through `muddie --mcp`:
//! on this computer only, to who has its key, which it leaves where only
//! the user can read it. What is asked is handed to the window, which does
//! it between frames and answers.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use serde_json::{Value, json};

/// One thing asked of the window, and where its answer goes.
pub struct Asked {
    pub tool: String,
    pub arguments: Value,
    pub answer: Sender<Result<String, String>>,
}

/// Listening, while switched on.
pub struct Listening {
    pub asked: Receiver<Asked>,
    door: PathBuf,
    on: Arc<AtomicBool>,
}

impl Listening {
    /// Starts listening, and leaves at `door` where and the key: `wake` is
    /// called as something is asked, for the window to take it.
    pub fn start(door: PathBuf, wake: impl Fn() + Send + 'static) -> Result<Self, String> {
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
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if !listening.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(stream) = stream else {
                    continue;
                };
                let tell = tell.clone();
                let key = key.clone();
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let answer = take(&line, &key, &tell, &wake);
                let said = match answer {
                    Ok(text) => json!({"ok": true, "text": text}),
                    Err(why) => json!({"ok": false, "text": why}),
                };
                let mut stream = reader.into_inner();
                let _ = writeln!(stream, "{said}");
            }
        });
        Ok(Self { asked, door, on })
    }
}

impl Drop for Listening {
    /// Stops listening, and takes the door away.
    fn drop(&mut self) {
        self.on.store(false, Ordering::Relaxed);
        let _ = std::fs::remove_file(&self.door);
    }
}

/// What one line asked comes to: refused without the key, else what the
/// window answers.
fn take(line: &str, key: &str, tell: &Sender<Asked>, wake: &impl Fn()) -> Result<String, String> {
    let asked: Value = serde_json::from_str(line).map_err(|_| "not understood".to_owned())?;
    if asked["key"].as_str() != Some(key) {
        return Err("the key is not Muddie's".to_owned());
    }
    let (answer, answered) = channel();
    let tool = asked["tool"].as_str().unwrap_or_default().to_owned();
    (tell.send(Asked {
        tool,
        arguments: asked["arguments"].clone(),
        answer,
    }))
    .map_err(|_| "Muddie is closing".to_owned())?;
    wake();
    answered
        .recv_timeout(Duration::from_secs(20))
        .map_err(|_| "Muddie did not answer".to_owned())?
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
    file.write_all(text.as_bytes())
        .map_err(|error| error.to_string())
}
