# Muddie

A modern, accessible MUD client written in Rust.

- **Made to be heard as well as seen.** Every line is read by the screen
  reader you use, and so reaches a braille display, or by the system's voice;
  there are keys to review earlier output, and the interface is exposed to
  screen readers. It works the same on Linux, Windows and macOS.
- **Scriptable in Luau**, in a sandbox: triggers, aliases, timers, key
  bindings, GMCP and MSDP handlers, and a map you can feed from any source.
  Scripts someone shares with you cannot touch your files.
- **No scripting needed** for the common things: triggers, aliases and keys
  can be made in a window.
- **An automapper** that draws as you walk, finds routes, and walks them one
  confirmed step at a time.
- **Sessions in tabs**, profiles with their own scripts and map, logging,
  reconnection, search, clickable links, themes, and English and Spanish.
- **Protocols:** GMCP, MSDP, MSSP, MCCP2, MCCP3, MXP, MSP, TLS.

An AI can set Muddie up for you, in your own words: [docs/ai.md](docs/ai.md).

Leer en [español](README.es.md).

## Installing

One way on each system, for your user alone, with no administrator:

- **Windows**: `muddie-windows-x86_64-setup.exe`, from the
  [latest release](https://github.com/midnattsol/muddie/releases/latest). It
  puts Muddie in the Start menu and in Settings to be removed.
- **macOS**: `muddie-macos-aarch64.dmg`, from the same page; drag Muddie to
  Applications. It is not signed by a developer known to Apple, so the first
  time open it with Open in the menu of a right click.
- **Linux**: in a terminal,

  ```
  curl -fsSL https://github.com/midnattsol/muddie/releases/latest/download/install.sh | sh
  ```

  It fetches the latest release, checks it against the sums published with
  it, and installs it in `~/.local`, with its entry in the menu of
  applications. To take it away, keeping your profiles and maps:

  ```
  curl -fsSL https://github.com/midnattsol/muddie/releases/latest/download/uninstall.sh | sh
  ```

### Staying up to date

Each time it starts, Muddie looks whether a newer version is out, and if
so asks, in a message the screen reader reads: *Bring up to date*, or *Not
now*. Taken, it is got ready while you play and put in place when you
leave; the next time it says it was. Settings, General, switches the
looking off.

## Building

```
cargo build --release -p muddie
```

The binary is `target/release/muddie`. Building needs CMake and a C++
compiler; on Linux also the development files of D-Bus and Speech Dispatcher
(`sudo apt install cmake libdbus-1-dev libspeechd-dev pkg-config` on Debian
and Ubuntu), without which the program is built mute. Muddie mixes the
sounds itself; on Linux the mix is heard through `pw-cat`, `pacat` or
`aplay`, whichever is installed.

Besides `cargo test`, `dbus-run-session -- tests/orca/run.sh
target/release/muddie` checks Muddie with Orca in a desktop of its own that
nobody sees or hears (it needs Orca, Xvfb and xdotool); the CI runs it every
night.

## Installing on Linux from the source

```
./install.sh
```

It builds Muddie and installs it for your user in `~/.local`, as the
release does: the program, its entry in the menu of applications, and its
icon. `./uninstall.sh` takes it away again and keeps your profiles and maps.

The icon is made from `assets/icon.png` by `assets/make-icons.sh`.

## Using

```
muddie mud.example.org 4000
```

See the [manual](docs/manual.md), [your first scripts](docs/first-scripts.md),
the [scripting reference](docs/scripting.md),
the guide to [making a plugin](docs/plugins.md) and the
[example scripts](examples/scripts).

## State of the project

Muddie is new. It is developed and tested on Linux; the Windows and macOS
builds compile but have had little use, and reports from screen reader users
are especially welcome.

## Licence

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT licence](LICENSE-MIT), at your option.
