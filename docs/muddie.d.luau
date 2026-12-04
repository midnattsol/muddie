-- What scripts are given by Muddie, for an editor that checks Luau, such as one
-- with luau-lsp: give it this file as a definitions file. What each does is in
-- scripting.md.

-- What is switched: by its place, "Folder/Name", and by its tags.
type Switched = { place: string?, tags: (string | { string })? }

-- How something is heard.
type Aloud = "usual" | "never" | "wait" | "cut"
type Heard = { aloud: Aloud?, always: boolean? }

-- A text, or the texts by language: { en = "Hello", es = "Hola" }.
type Texts = { [string]: string }

-- What a script makes.
type Made = {
    enable: (self: Made) -> boolean,
    disable: (self: Made) -> boolean,
    toggle: (self: Made) -> boolean,
    enabled: (self: Made) -> boolean,
    remove: (self: Made) -> boolean,
    left: (self: Made) -> number?,
    check: (self: Made, on: boolean) -> boolean?,
}

-- The groups of a pattern: by number, from 0, the whole match, and by name.
type Groups = { [number | string]: string }

type Colour = string | number
type Span = {
    text: string,
    fg: Colour?,
    bg: Colour?,
    bold: boolean,
    italic: boolean,
    underline: boolean,
    inverse: boolean,
}

-- The line a trigger is looking at.
type Line = {
    read text: string,
    read prompt: boolean,
    read spans: { Span },
    hide: (self: Line) -> (),
    mute: (self: Line) -> (),
    read: (self: Line, text: string | Texts, options: Heard?) -> (),
    replace: (self: Line, text: string | Texts) -> boolean,
    split: (self: Line, at: number?) -> boolean,
    paint: (self: Line, fg: Colour?, bg: Colour?) -> (),
    link: (self: Line, command: string, options: { hint: (string | Texts)? }?) -> boolean,
    to_panel: (self: Line, name: string) -> (),
}

-- Sending, showing and saying.
declare function send(text: string): ()
declare function echo(text: string | Texts, options: Heard?): ()
declare function speak(text: string | Texts, options: Heard?): ()
declare function notify(text: string | Texts, options: { aloud: Aloud? }?): ()
declare function log(text: string): ()
declare function hush(): ()
declare function tr(texts: string | Texts): string
declare function expand(text: string): string

-- Triggers, aliases, keys and timers.
type TriggerOptions = {
    place: string?,
    tags: (string | { string })?,
    once: boolean?,
    prompt: boolean?,
}
type AliasOptions = { place: string?, tags: (string | { string })?, once: boolean? }
declare function trigger(pattern: string, fn: (m: Groups, line: Line) -> (), options: TriggerOptions?): Made
declare function alias(pattern: string, fn: (m: Groups, input: string) -> (), options: AliasOptions?): Made
declare function macro(key: string, action: string | () -> (), options: Switched?): Made
declare function after(seconds: number, fn: () -> (), options: Switched?): Made
declare function every(seconds: number, fn: () -> (), options: Switched?): Made

-- Waiting.
type Lines = { till: string?, count: number?, timeout: number? }
declare wait: ((seconds: number) -> ())
    & ((what: "line", pattern: string, options: { timeout: number?, prompt: boolean? }?) -> (Groups?, Line?))
    & ((what: string, options: { [string]: any }?) -> ...any)
    & ((what: string, name: string, options: { [string]: any }?) -> ...any)
declare function lines(options: Lines): () -> Line?

-- Listening. A name, where it takes one; the function; and the options, which
-- are those of a gauge, or where it is switched. The function is given:
--   gmcp, msdp, var, emit,
--   setting, channel         the data and the name
--   gauge                    a Gauge and a Change
--   send                     the text; what it returns is sent instead
--   room                     the Room the player is now in, and the id before
--   the others               their data, and what they are
type Change = { was: Gauge, came: { Effect }, gone: { Effect } }
type Listened = "gmcp" | "msdp" | "var" | "emit" | "setting" | "gauge" | "channel" | "send" | "room" | "connect" | "disconnect" | "focus" | "reader" | "panel" | "mxp"
type Handler = (...any) -> ...any
type Listening = { under: number?, over: number?, place: string?, tags: (string | { string })? }
declare function on(what: Listened, name: string | Handler, fn: (Handler | Listening)?, options: Listening?): Made
declare function emit(name: string, data: any): ()

-- What the MUD sends besides text.
type Gmcp = {
    get: (package: string) -> any,
    send: (package: string, data: any) -> (),
    merge: (...string) -> (),
    support: (...string) -> (),
}
type Msdp = {
    get: (variable: string) -> any,
    send: (command: string, ...string) -> (),
    report: (...string) -> (),
}
type Mssp = { get: () -> { [string]: string } }
declare gmcp: Gmcp
declare msdp: Msdp
declare mssp: Mssp

-- Gauges. Their switches are those of every kind.
type Effect = { name: string, about: string?, colour: string? }
type Gauge = {
    name: string,
    place: string?,
    kind: "bar" | "cells" | "number" | "light" | "text" | "effects",
    value: number?,
    max: number?,
    percent: number?,
    on: boolean?,
    text: string?,
    items: { Effect }?,
}
type GaugeSet = {
    value: number?,
    on: boolean?,
    max: number?,
    kind: ("bar" | "cells" | "number" | "light" | "text" | "effects")?,
    colour: Colour?,
    off_colour: Colour?,
    text: (string | Texts)?,
    steps: { { under: number, colour: string } }?,
    -- Each effect: its name, or a table of what is told of it; or, by
    -- name, whether it is on.
    items: { string | { name: (string | Texts)?, about: (string | Texts)?, colour: string? } } | { [string]: boolean | { about: (string | Texts)?, colour: string? } }?,
    aloud: (Aloud | "lowest")?,
    always: boolean?,
    panel: string?,
    place: string?,
    tags: (string | { string })?,
}
type Gauges = {
    set: (name: string, gauge: GaugeSet) -> (),
    get: (name: string) -> Gauge?,
    all: () -> { Gauge },
    remove: (name: string, options: Switched?) -> (),
    enable: (place: string) -> boolean,
    disable: (place: string) -> boolean,
    toggle: (place: string) -> boolean,
    enabled: (place: string) -> boolean,
    places: () -> { string },
}
declare gauges: Gauges

-- Switching what there is of a kind, by its place.
type Kind = {
    enable: (place: string) -> boolean,
    disable: (place: string) -> boolean,
    toggle: (place: string) -> boolean,
    enabled: (place: string) -> boolean,
    places: () -> { string },
}
declare triggers: Kind
declare aliases: Kind
declare macros: Kind
declare timers: Kind
declare scripts: Kind
-- Switching everything of every kind that carries a tag.
type Tags = {
    enable: (tag: string) -> boolean,
    disable: (tag: string) -> boolean,
    toggle: (tag: string) -> boolean,
    enabled: (tag: string) -> boolean,
    all: () -> { string },
}
declare tags: Tags

-- Panels, channels and sounds.
type Panels = {
    set: (name: string, text: string | Texts) -> (),
    add: (name: string, text: string | Texts, options: Heard?) -> (),
    clear: (name: string) -> (),
    size: (name: string?) -> { columns: number, rows: number }?,
}
type Channels = {
    say: (name: string, text: string | Texts, options: { panel: string?, aloud: Aloud?, always: boolean? }?) -> (),
    open: (name: string, options: { panel: string? }?) -> (),
    close: (name: string) -> (),
    all: () -> { string },
}
type Sound = { stop: (self: Sound) -> (), playing: (self: Sound) -> boolean, volume: (self: Sound, volume: number) -> () }
type SoundOptions = {
    volume: number?,
    loop: boolean?,
    start: number?,
    finish: number?,
    fade_in: number?,
    fade_out: number?,
    pan: number?,
    group: string?,
}
type Sounds = { play: (file: string, options: SoundOptions?) -> Sound, stop: () -> (), volume: (group: string, volume: number?) -> number, fetch: (names: { string }) -> () }
declare panels: Panels
declare channels: Channels
declare sounds: Sounds
declare output: { last: (count: number?) -> { string } }

-- A list to choose from, and the clipboard.
type Choosable = string | number | Texts | { text: string | Texts, about: (string | Texts)? }
declare function choose(items: { Choosable }, fn: (index: number?, text: string?) -> (), options: { title: (string | Texts)? }?): ()
declare clipboard: { set: (text: string) -> (), get: () -> string? }

-- Something to do, offered in the palette; ticked, for a switch.
declare function action(name: string | Texts, fn: (on: boolean?) -> (), options: { checked: boolean?, map: boolean? }?): Made

-- The session, and what is kept in it.
type Session = {
    read connected: boolean,
    read host: string,
    read profile: string?,
    read reader: boolean,
    read focused: boolean,
    separator: (string | false)?,
    input: string?,
    game_aloud: boolean?,
    completions: (name: string, words: { string }?) -> (),
    feed: (text: string) -> (),
}
declare session: Session
declare vars: { [string]: any }

-- Muddie's shortcuts, by name: read, a list of keys; set, a key, a list of
-- keys, false for none, or nil for those it had.
type Shortcut = { name: string, context: string, about: string, keys: { string } }
declare shortcuts: { all: () -> { Shortcut }, [string]: any }

-- The map. A room is given by its number, a mark or a name.
type RoomRef = number | string
type Room = {
    id: number,
    name: string,
    area: string,
    x: number,
    y: number,
    z: number,
    cost: number,
    avoid: boolean,
    colour: string?,
    note: string,
    renamed: boolean,
    added: boolean,
    shape: string?,
    symbol: string,
    exits: { [string]: number },
}
type Seen = { name: string?, exits: { string }?, came: string? }
type Exit = { to: number, cost: number, blocked: boolean, command: string?, custom: boolean }
type Drawing = { wrong_exits: number, stacked: number }
type MapTable = {
    native: boolean?,
    persist: boolean?,
    learn: boolean?,
    language: string?,
    direction_words: { [string]: string | { string } }?,
    names: { region: string?, exits: string? }?,
    visit: (room: { [string]: any }) -> number,
    set_room: (room: { [string]: any }) -> number,
    arrive: (seen: Seen) -> number?,
    add: (seen: Seen) -> (number?, "made" | "found" | "lost" | "unnamed" | "known" | "alike"),
    set_here: (room: RoomRef) -> boolean,
    candidates: () -> { number },
    clear: () -> (),
    room: (room: RoomRef?) -> Room?,
    find: (text: string, options: { exact: boolean? }?) -> { number },
    way: (to: RoomRef, from: RoomRef?) -> { string }?,
    go: (to: RoomRef) -> boolean,
    stop: () -> (),
    fail_move: () -> (),
    import: (address: string) -> (),
    check_newer: (address: string, fn: () -> ()) -> (),
    count: () -> number,
    exit: (from: RoomRef, direction: string) -> Exit?,
    edit_exit: (
        from: RoomRef,
        direction: string,
        changes: { to: RoomRef?, cost: number?, blocked: boolean?, command: string? }
    ) -> boolean,
    remove_exit: (from: RoomRef, direction: string) -> boolean,
    remove_room: (room: RoomRef) -> boolean,
    edit_room: (
        room: RoomRef,
        changes: {
            name: string?,
            note: string?,
            cost: (number | false)?,
            avoid: boolean?,
            colour: (string | number | false)?,
            shape: ("square" | "circle" | "diamond" | "hexagon" | false)?,
            symbol: (string | false)?,
            x: number?,
            y: number?,
            z: number?,
        }
    ) -> boolean,
    direction: (word: string) -> string?,
    marks: () -> { [string]: number },
    mark: (name: string, room: RoomRef?) -> boolean,
    areas: () -> { string },
    id: (room: RoomRef) -> number?,
    tidy: (area: string?) -> (number, { now: Drawing, tidied: Drawing }?),
    undo: () -> boolean,
    show_area: (area: string) -> (),
}
declare map: MapTable

-- Which Muddie, and which API: within one, nothing is taken away.
declare muddie: { read api: number, read version: string }

-- Where the script running is: its place, the folder of it, and the
-- plugin it is of.
declare script: { read place: string, read folder: string, read plugin: string? }

-- What a plugin lets the player choose, declared: read and set by name.
type SettingSpec = {
    kind: "switch" | "choice" | "number" | "text",
    label: string | Texts,
    about: (string | Texts)?,
    default: any,
    choices: { { value: string, label: string | Texts } }?,
    min: number?,
    max: number?,
    step: number?,
}
type PluginSettings = { define: (name: string, spec: SettingSpec) -> any, [string]: any }
declare settings: PluginSettings

-- What a plugin keeps for itself, apart from the player's variables.
declare store: { [string]: any }
