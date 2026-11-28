-- Ways of playing Reinos de Leyenda, each reading more or less of the game:
--
--   original   everything as the game writes it
--   combat     what matters in a fight, said short: who comes and goes,
--              what is said in the room, what happens to you
--   xp         as combat, and the lines of killing and of experience
--              not read: for gaining experience while listening to the
--              channels
--   idle       the room and the tells not read, only kept to read later
--
-- And the game read aloud or not at all, apart from the mode.
--
-- The mode is the plugin's setting "mode", which Muddie shows in the
-- plugin's tab and the palette: whoever changes it, the palette, the alias
-- "modo" (the next, or "modo xp"), another script of the plugin, or the
-- player's AI, it is put in place and said once as it changes. A big hit
-- leaves xp, being attacked leaves idle. The next mode is asked for with
-- emit("reinos:next_mode"), as the key of keys.luau does. What is read
-- short is so while the tag "reinos-brief" is on, which original switches
-- off.

local MODES = { "original", "combat", "xp", "idle" }
local NAMES = {
    original = { en = "Original", es = "Original" },
    combat = { en = "Combat", es = "Combate" },
    xp = { en = "Experience", es = "Experiencia" },
    idle = { en = "Idle", es = "Inactivo" },
}
-- What a player types for each, in either language.
local TYPED = {
    original = "original",
    combate = "combat",
    combat = "combat",
    xp = "xp",
    experiencia = "xp",
    idle = "idle",
    inactivo = "idle",
}

local choices = {}
for _, mode in MODES do
    table.insert(choices, { value = mode, label = NAMES[mode] })
end
settings.define("mode", {
    kind = "choice",
    default = "combat",
    label = { en = "Way of playing", es = "Modo de juego" },
    about = {
        en = "How much of the game is read: all of it, what matters in a fight, that and not the experience, or almost nothing.",
        es = "Cuánto del juego se lee: todo, lo que importa en un combate, eso sin la experiencia, o casi nada.",
    },
    choices = choices,
})

-- The mode there is: combat until another is chosen.
local function current(): string
    return settings.mode
end

-- Switches what each mode switches.
local function apply(mode: string)
    if mode == "original" then
        tags.disable("reinos-brief")
    else
        tags.enable("reinos-brief")
    end
end

-- Chooses a mode: put in place as the setting changes, below.
local function choose_mode(mode: string)
    settings.mode = mode
end

-- The next mode after the one there is.
local function next_mode()
    local now = current()
    for index, mode in MODES do
        if mode == now then
            choose_mode(MODES[index % #MODES + 1])
            return
        end
    end
    choose_mode(MODES[1])
end

-- The mode put in place, and said, as the setting changes.
apply(current())
on("setting", "mode", function(mode)
    apply(mode)
    emit("reinos:event", { kind = "mode", mode = mode })
    speak({ en = `Mode: {NAMES[mode].en}.`, es = `Modo: {NAMES[mode].es}.` }, { aloud = "cut" })
end)

action({ en = "Next way of playing (mode)", es = "Siguiente modo de juego" }, next_mode)

alias("^modo$", next_mode, { place = `{script.folder}/Modes/Next` })
alias("^modo (\\w+)$", function(m)
    local mode = TYPED[m[1]:lower()]
    if mode then
        choose_mode(mode)
    else
        speak({
            en = "The modes are original, combate, xp and inactivo.",
            es = "Los modos son original, combate, xp e inactivo.",
        })
    end
end, { place = `{script.folder}/Modes/Choose` })

on("emit", "reinos:next_mode", next_mode)

-- What mode it is, without changing it.
alias("^modo\\?$", function()
    local mode = current()
    speak({ en = `Mode: {NAMES[mode].en}.`, es = `Modo: {NAMES[mode].es}.` })
end, { place = `{script.folder}/Modes/Which` })

---------------------------------------------------------------------------
-- Quiet: the game not read aloud at all, what Muddie says still is. Back
-- with the same alias or action.

local function quiet()
    local reading = not session.game_aloud
    session.game_aloud = reading
    emit("reinos:event", { kind = "quiet", on = not reading })
    speak(if reading
        then { en = "The game is read aloud again.", es = "Se vuelve a leer el juego." }
        else { en = "Quiet: the game is not read.", es = "Silencio: el juego no se lee." },
        { always = true })
end

action({ en = "Quiet: the game not read", es = "Silencio: no leer el juego" }, quiet)
alias("^silencio$", quiet, { place = `{script.folder}/Modes/Quiet` })
on("emit", "reinos:quiet", quiet)
