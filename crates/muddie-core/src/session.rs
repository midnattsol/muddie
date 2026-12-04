//! A live connection to a MUD: a background task that owns the socket and
//! talks to the frontend through channels.

use std::collections::VecDeque;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use tokio_rustls::rustls::crypto::CryptoProvider;
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio_rustls::rustls::{
    self, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};

use crate::negotiate::Config;
use crate::pipeline::{Event, Pipeline};

#[derive(Debug, Clone)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    /// Whether the server's TLS certificate must be valid. Turning this
    /// off allows the self-signed certificates many MUDs use, at the cost
    /// of not knowing who is on the other end.
    pub verify_certificate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Send one line of input; the line ending is added here.
    Send(String),
    /// Send a line that is secret, such as a password: it is never told
    /// as sent, whether the server hides what is typed or not.
    SendSecret(String),
    /// The output area changed size, in character cells.
    Resize(u16, u16),
    /// Send a GMCP message; `data` is JSON, or empty for none.
    Gmcp {
        package: String,
        data: String,
    },
    /// The GMCP modules wanted now, as `"Name version"`: the server is
    /// told what was added and what was removed, or all of them when it
    /// turns GMCP on.
    GmcpSupports(Vec<String>),
    /// Whether a screen reader is what reads the session aloud now.
    ScreenReader(bool),
    /// Send an MSDP message such as `REPORT` with variable names.
    Msdp {
        variable: String,
        values: Vec<String>,
    },
    /// Send a telnet no-operation, so an idle connection is not dropped.
    KeepAlive,
    /// Tell, or stop telling, what arrives of the protocols that are
    /// otherwise only passed over, and what goes over telnet either way,
    /// for the debugging view and the record of a run.
    Trace(bool),
    Disconnect,
}

/// Handle to a running session. Dropping it closes the connection.
pub struct Session {
    pub commands: mpsc::UnboundedSender<Command>,
    /// Ends with [`Event::Disconnected`], after which the channel closes.
    pub events: mpsc::UnboundedReceiver<Event>,
}

/// Starts connecting in the background. Must be called inside a tokio
/// runtime. Connection failures arrive as [`Event::Disconnected`].
pub fn connect(target: Target, mut config: Config) -> Session {
    let (commands, command_rx) = mpsc::unbounded_channel();
    let (event_tx, events) = mpsc::unbounded_channel();
    config.tls = target.tls;
    tokio::spawn(async move {
        let error = drive(&target, config, command_rx, &event_tx).await.err();
        let _ = event_tx.send(Event::Disconnected(error.map(|e| e.to_string())));
    });
    Session { commands, events }
}

/// How long reaching the server, and agreeing on encryption with it, may
/// take: one that takes it and says nothing is given up.
const PATIENCE: Duration = Duration::from_secs(30);

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

/// Accepts whatever certificate the server presents, while still checking
/// that the server holds its private key.
#[derive(Debug)]
struct AnyCertificate(Arc<CryptoProvider>);

impl ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algorithms = &self.0.signature_verification_algorithms;
        rustls::crypto::verify_tls12_signature(message, cert, dss, algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algorithms = &self.0.signature_verification_algorithms;
        rustls::crypto::verify_tls13_signature(message, cert, dss, algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

async fn open(target: &Target) -> io::Result<Box<dyn Stream>> {
    let tcp = TcpStream::connect((target.host.as_str(), target.port)).await?;
    tcp.set_nodelay(true)?;
    if !target.tls {
        return Ok(Box::new(tcp));
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let builder = ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?;
    let tls_config = if target.verify_certificate {
        let mut roots = RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        builder.with_root_certificates(roots).with_no_client_auth()
    } else {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
            .with_no_client_auth()
    };
    let name = ServerName::try_from(target.host.clone()).map_err(io::Error::other)?;
    let stream = TlsConnector::from(Arc::new(tls_config))
        .connect(name, tcp)
        .await?;
    Ok(Box::new(stream))
}

async fn drive(
    target: &Target,
    config: Config,
    mut commands: mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> io::Result<()> {
    // While it connects, it can be told to stop: what else it is told
    // waits for the connection.
    let mut early = VecDeque::new();
    let opening = tokio::time::timeout(PATIENCE, open(target));
    tokio::pin!(opening);
    let stream = loop {
        tokio::select! {
            opened = &mut opening => {
                break opened.map_err(|_| {
                    io::Error::new(io::ErrorKind::TimedOut, "the server did not answer")
                })??;
            }
            command = commands.recv() => match command {
                Some(Command::Disconnect) | None => return Ok(()),
                Some(command) => early.push_back(command),
            },
        }
    };
    drive_stream(stream, config, early, commands, events).await
}

async fn drive_stream<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    config: Config,
    mut early: VecDeque<Command>,
    mut commands: mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> io::Result<()> {
    let (mut reader, mut writer) = tokio::io::split(stream);
    let _ = events.send(Event::Connected);

    let mut pipeline = Pipeline::new(config);
    let mut buf = vec![0u8; 8192];
    let mut outgoing = Vec::new();
    let mut written = 0usize;
    let mut write_deadline = tokio::time::Instant::now() + PATIENCE;
    let mut batch = Vec::new();
    loop {
        let was_empty = written == outgoing.len();
        tokio::select! {
            read = reader.read(&mut buf) => {
                let n = read?;
                if n == 0 {
                    return Ok(());
                }
                pipeline.receive(&buf[..n], &mut outgoing, &mut batch)?;
            }
            command = next_command(&mut early, &mut commands) => match command {
                Some(Command::Send(line)) => {
                    pipeline.send_line(&line, false, &mut outgoing, &mut batch);
                }
                Some(Command::SendSecret(line)) => {
                    pipeline.send_line(&line, true, &mut outgoing, &mut batch);
                }
                Some(Command::Resize(w, h)) => pipeline.set_window(w, h, &mut outgoing),
                Some(Command::Gmcp { package, data }) => {
                    pipeline.send_gmcp(&package, &data, &mut outgoing);
                }
                Some(Command::GmcpSupports(modules)) => {
                    pipeline.set_gmcp_supports(modules, &mut outgoing);
                }
                Some(Command::Msdp { variable, values }) => {
                    pipeline.send_msdp(&variable, &values, &mut outgoing);
                }
                Some(Command::ScreenReader(on)) => {
                    pipeline.set_screen_reader(on, &mut outgoing);
                }
                Some(Command::KeepAlive) => pipeline.keep_alive(&mut outgoing),
                Some(Command::Trace(on)) => pipeline.set_trace(on),
                Some(Command::Disconnect) | None => {
                    let _ = tokio::time::timeout(Duration::from_secs(1), writer.shutdown()).await;
                    return Ok(());
                }
            },
            sent = writer.write(&outgoing[written..]), if written < outgoing.len() => {
                let n = sent?;
                if n == 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "connection closed while writing",
                    ));
                }
                written += n;
                if written == outgoing.len() {
                    outgoing.clear();
                    written = 0;
                } else {
                    write_deadline = tokio::time::Instant::now() + PATIENCE;
                }
            }
            () = tokio::time::sleep_until(write_deadline), if written < outgoing.len() => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the server stopped reading",
                ));
            }
        }
        if was_empty && written < outgoing.len() {
            write_deadline = tokio::time::Instant::now() + PATIENCE;
        }
        pipeline.take_told(&mut batch);
        for event in batch.drain(..) {
            if events.send(event).is_err() {
                return Ok(());
            }
        }
    }
}

/// The next command: those told while connecting first, as they came.
async fn next_command(
    early: &mut VecDeque<Command>,
    commands: &mut mpsc::UnboundedReceiver<Command>,
) -> Option<Command> {
    match early.pop_front() {
        Some(command) => Some(command),
        None => commands.recv().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stalled_write_does_not_block_reads_or_disconnect() {
        let (client, mut server) = tokio::io::duplex(16);
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (evt_tx, mut evt_rx) = mpsc::unbounded_channel();

        let task = tokio::spawn(async move {
            drive_stream(client, Config::default(), VecDeque::new(), cmd_rx, &evt_tx).await
        });

        assert_eq!(evt_rx.recv().await, Some(Event::Connected));
        // Fill the 16-byte duplex buffer while the server never reads.
        cmd_tx
            .send(Command::Send("a".repeat(4096)))
            .expect("send command");
        // The server can still send a line and the client still receives it.
        server.write_all(b"hello\r\n").await.unwrap();
        let line = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                match evt_rx.recv().await {
                    Some(Event::Line(line)) => return line.text(),
                    Some(_) => continue,
                    None => panic!("channel closed before line"),
                }
            }
        })
        .await
        .expect("read was blocked by stalled write");
        assert_eq!(line, "hello");

        // Disconnect still completes promptly even though the write is stalled.
        cmd_tx.send(Command::Disconnect).unwrap();
        let result = tokio::time::timeout(Duration::from_secs(3), task)
            .await
            .expect("disconnect was blocked by stalled write")
            .unwrap();
        assert!(result.is_ok());
    }
}
