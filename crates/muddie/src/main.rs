// A test may be as long as what it tells.
#![cfg_attr(test, allow(clippy::too_many_lines))]
// A window of its own on Windows, with no console behind it.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod autosave;
mod brand;
mod check;
mod complete;
mod debug;
#[cfg(test)]
mod docs;
mod history;
mod i18n;
mod keypad;
mod languages;
mod logger;
mod luau;
mod mapfetch;
mod mapview;
mod mcp;
mod media;
mod output;
mod output_style;
mod panels;
mod plugin_sounds;
mod plugins;
mod profile;
mod rules;
mod secrets;
mod settings;
mod shortcuts;
mod syntax;
mod tab;
mod templates;
mod theme;
mod upgrade;
mod voice;
mod webfetch;
mod whole;
mod widgets;
mod zipread;

use std::sync::{Arc, Mutex};

use eframe::egui;
use muddie_core::Target;
use winit::event_loop::EventLoop;

use crate::profile::Profiles;
use crate::tab::Startup;

const USAGE: &str =
    "usage: muddie [--speech] [--script FILE]... [--profile NAME | HOST PORT [--tls] [--insecure]]
              [--debug]
       muddie --version
       muddie --mcp
       muddie --check PATH...
       muddie --help

  --mcp    the server, over MCP, through which an AI sets up the Muddie that is
           open, once Settings, General, lets it.

  --check  reads scripts, folders of them, plugins' folders, translations
           (.po) and languages' words (.toml in a folder languages) as Muddie
           reads them, without a window: one line for each mistake, and
           exits 1 if there is any.

  --debug  shows on the standard output everything that happens: what goes over
           the protocols (GMCP<, GMCP>, MSDP, TELNET...), the game's text, what
           is sent, what the client says, the scripts' errors and logs, and
           the map. Passwords are never shown. To keep it: muddie --debug | tee";

/// How it was asked to start, and whether to show everything it does.
fn parse_args(args: &[String]) -> Result<(Startup, bool), String> {
    let mut startup = Startup {
        profiles: Profiles::in_config_dir(),
        profile: None,
        target: None,
        speech: false,
        scripts: Vec::new(),
        download: Default::default(),
    };
    let (mut tls, mut insecure, mut debugging) = (false, false, false);
    let mut positional = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--tls" => tls = true,
            "--insecure" => insecure = true,
            "--speech" => startup.speech = true,
            "--debug" => debugging = true,
            "--script" => startup.scripts.push(args.next().ok_or(USAGE)?.into()),
            "--profile" => startup.profile = Some(args.next().ok_or(USAGE)?.clone()),
            flag if flag.starts_with("--") => return Err(USAGE.to_owned()),
            _ => positional.push(arg.as_str()),
        }
    }
    startup.target = match positional.as_slice() {
        [] if !tls && !insecure => None,
        [host, port] if startup.profile.is_none() => Some(Target {
            host: (*host).to_owned(),
            port: port.parse().map_err(|_| format!("invalid port: {port}"))?,
            tls,
            verify_certificate: !insecure,
        }),
        _ => return Err(USAGE.to_owned()),
    };
    Ok((startup, debugging))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // What it is, and what it can speak through, without a window: to
    // check that it was built and installed whole.
    // Each of these alone: elsewhere, as after --script, it is a name.
    let alone = |flag: &str| args.len() == 1 && args[0] == flag;
    if alone("--help") || alone("-h") {
        println!("{USAGE}");
        return Ok(());
    }
    if alone("--version") {
        println!("muddie {}", env!("CARGO_PKG_VERSION"));
        println!("speech: {}", muddie_speech::built_in().join(", "));
        return Ok(());
    }
    // The server an AI's client starts, to set up the Muddie that is open.
    // Scripts and plugins checked without a window.
    if args.first().is_some_and(|first| first == "--check") {
        let paths = &args[1..];
        if paths.is_empty() {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
        std::process::exit(if check::run(paths) { 0 } else { 1 });
    }
    if alone("--mcp") {
        mcp::serve();
        return Ok(());
    }
    let startup = match parse_args(&args) {
        Ok((startup, debugging)) => {
            // Everything that happens, on the standard output, if asked.
            if debugging {
                debug::start();
            }
            startup
        }
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };

    // Sessions run on this runtime; the UI keeps the main thread.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("failed to start the async runtime");
    let _guard = runtime.enter();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Muddie")
            .with_maximized(true)
            .with_app_id(brand::APP_ID)
            .with_icon(std::sync::Arc::new(eframe::icon_data::from_png_bytes(
                brand::ICON_PNG,
            )?))
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([640.0, 400.0]),
        ..Default::default()
    };
    // The application runs inside an event loop of our own, so that the
    // keys of the numeric keypad can be told apart on the way in.
    let event_loop = EventLoop::<eframe::UserEvent>::with_user_event().build()?;
    let pressed = keypad::Pressed::default();
    let ctx = Arc::new(Mutex::new(None));
    let (for_app, ctx_for_app) = (Arc::clone(&pressed), Arc::clone(&ctx));
    let app = eframe::create_native(
        "muddie",
        options,
        Box::new(move |cc| {
            *ctx_for_app.lock().expect("context lock") = Some(cc.egui_ctx.clone());
            Ok(Box::new(app::App::new(cc, startup, for_app)))
        }),
        &event_loop,
    );
    event_loop.run_app(&mut keypad::Watcher {
        app,
        pressed,
        ctx,
        composing: false,
    })?;
    Ok(())
}
