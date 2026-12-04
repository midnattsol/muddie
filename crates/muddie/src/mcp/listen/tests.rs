use super::*;
use std::io::{BufRead, BufReader};

fn door(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/listen-tests");
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(format!("{name}.json"))
}

fn port_of(door: &std::path::Path) -> u16 {
    let left: Value = serde_json::from_str(&std::fs::read_to_string(door).unwrap()).unwrap();
    left["port"].as_u64().unwrap() as u16
}

/// Asks with the key at `door`, answering it from here as the window
/// would.
fn asked_and_answered(listening: &Listening, door: &std::path::Path) -> String {
    let left: Value = serde_json::from_str(&std::fs::read_to_string(door).unwrap()).unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", port_of(door))).unwrap();
    let asked = json!({"key": left["key"], "tool": "ping", "arguments": {}});
    writeln!(stream, "{asked}").unwrap();
    let one = listening
        .asked
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
    one.answer.send(Ok(format!("{} done", one.tool))).unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    line
}

#[test]
fn one_that_says_nothing_holds_no_one_else_up() {
    let door = door("stalled");
    let listening = Listening::start(door.clone(), || {}).unwrap();
    // One connects and says nothing, and one sends without end.
    let _quiet = TcpStream::connect(("127.0.0.1", port_of(&door))).unwrap();
    let mut endless = TcpStream::connect(("127.0.0.1", port_of(&door))).unwrap();
    let flood = vec![b'x'; 1024 * 1024];
    std::thread::spawn(move || while endless.write_all(&flood).is_ok() {});
    let line = asked_and_answered(&listening, &door);
    assert!(line.contains("ping done"), "{line}");
}

#[test]
fn closing_one_muddie_leaves_the_door_of_another() {
    let door = door("two");
    let first = Listening::start(door.clone(), || {}).unwrap();
    let second = Listening::start(door.clone(), || {}).unwrap();
    let port = port_of(&door);
    drop(first);
    assert_eq!(port_of(&door), port, "the second's door was taken away");
    let line = asked_and_answered(&second, &door);
    assert!(line.contains("ping done"), "{line}");
    drop(second);
    assert!(!door.exists());
    // Stopped, it no longer listens.
    std::thread::sleep(Duration::from_millis(100));
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
}

/// One that says what it asks a byte at a time, never done in time, is
/// let go: it does not hold its place for ever.
#[test]
fn one_that_says_too_slowly_is_let_go() {
    let door = door("slow");
    let _listening = Listening::start(door.clone(), || {}).unwrap();
    let mut slow = TcpStream::connect(("127.0.0.1", port_of(&door))).unwrap();
    // Before it is let go: a Mac refuses it on a socket closed.
    slow.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let started = std::time::Instant::now();
    let mut answered = String::new();
    for byte in b"{\"key\": \"" {
        if slow.write_all(&[*byte]).is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let _ = BufReader::new(slow).read_line(&mut answered);
    assert!(answered.is_empty(), "{answered}");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn slot_guard_releases_on_panic_and_door_is_written_atomically() {
    let asking = Arc::new(AtomicUsize::new(1));
    let cloned = Arc::clone(&asking);
    let panicked = std::panic::catch_unwind(move || {
        let _slot = Slot(cloned);
        panic!("boom");
    });
    assert!(panicked.is_err());
    assert_eq!(asking.load(Ordering::SeqCst), 0);

    let path = door("atomic-door");
    leave(&path, "{\"port\":1,\"key\":\"k\"}").unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{\"port\":1,\"key\":\"k\"}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    let _ = std::fs::remove_file(&path);
}
