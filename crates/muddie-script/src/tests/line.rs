//! The line a trigger is given, and what it does with it.

use super::*;

#[test]
fn trigger_can_read_the_colours_of_its_line() {
    let mut engine = engine(
        r#"trigger("orc", function(m, line)
            local parts = {}
            for _, span in line.spans do
                table.insert(parts, `{span.text}:{span.fg}:{span.bold}`)
            end
            echo(table.concat(parts, "|") .. " " .. #line.spans)
        end)"#,
    );
    let span = |text: &str, style: Style| Span {
        text: text.into(),
        style,
    };
    let line = Line {
        spans: vec![
            span("An ", Style::default()),
            span(
                "orc",
                Style {
                    fg: Color::Indexed(1),
                    bold: true,
                    ..Style::default()
                },
            ),
            span(
                "!",
                Style {
                    fg: Color::Rgb(255, 128, 0),
                    ..Style::default()
                },
            ),
        ],
        links: Vec::new(),
        dest: None,
    };
    assert_eq!(engine.on_styled_line(&line, false), Some(line.clone()));
    assert_eq!(
        engine.take_actions(),
        [Action::Echo(
            "An :nil:false|orc:1:true|!:#ff8000:false 3".into()
        )]
    );
}

#[test]
fn trigger_can_paint_its_match_or_hide_the_line() {
    let mut engine = engine(
        r##"trigger("An (\\w+)", function(m, line) line:paint("bright yellow", "#102030") end)
        trigger("^secret", function(m, line) line:hide() end)
        trigger("^plaid", function(m, line) line:paint("plaid") end)"##,
    );
    let plain = |text: &str| Line {
        spans: vec![Span {
            text: text.into(),
            style: Style::default(),
        }],
        links: Vec::new(),
        dest: None,
    };
    let shown = engine.on_styled_line(&plain("An orc!"), false).unwrap();
    let styles: Vec<(&str, Color, Color)> = (shown.spans.iter())
        .map(|span| (span.text.as_str(), span.style.fg, span.style.bg))
        .collect();
    assert_eq!(
        styles,
        [
            ("An orc", Color::Indexed(11), Color::Rgb(0x10, 0x20, 0x30)),
            ("!", Color::Default, Color::Default),
        ]
    );
    assert_eq!(engine.on_styled_line(&plain("secret plans"), false), None);
    engine.on_line("plaid");
    assert!(error_text(&engine.take_actions()).contains("a colour is"));
}

/// What the triggers leave of a line: what is shown, and what is read.
fn looked(engine: &mut Engine, text: &str, prompt: bool) -> (Option<String>, Heard) {
    let mut line = Line::default();
    text.chars().for_each(|ch| line.push(ch, Style::default()));
    let shown = engine.on_styled_line(&line, prompt);
    (shown.map(|line| line.text()), engine.line_heard())
}

#[test]
fn a_line_is_read_muted_hidden_or_read_as_something_else() {
    let mut engine = engine(
        r#"trigger("^mute", function(m, line) line:mute() end)
        trigger("^hide", function(m, line) line:hide() end)
        trigger("^HP \\d+> (.*)$", function(m, line) line:read(m[1]) end)
        trigger("^last", function(m, line) line:mute() line:read("this") end)"#,
    );
    let mut now = |text: &str| looked(&mut engine, text, false);
    let shown = |text: &str| Some(text.to_owned());
    assert_eq!(now("as it is"), (shown("as it is"), Heard::AsIs));
    assert_eq!(now("mute it"), (shown("mute it"), Heard::Not));
    assert_eq!(now("hide it").0, None);
    assert_eq!(
        now("HP 10> A goblin."),
        (
            shown("HP 10> A goblin."),
            Heard::Instead("A goblin.".into())
        )
    );
    // Nothing to read is not read.
    assert_eq!(now("HP 10> "), (shown("HP 10> "), Heard::Not));
    // What is said last is what is done; each line begins anew.
    assert_eq!(now("last").1, Heard::Instead("this".into()));
    assert_eq!(now("other").1, Heard::AsIs);
}

#[test]
fn a_part_of_a_line_is_replaced_and_read_so() {
    let mut engine = engine(
        r#"trigger("orc", function(m, line) line:replace("pink orc") line:paint("red") end)
        trigger("here", function(m, line) line:replace("HERE") end)
        trigger("is", function(m, line) line:paint("green") end)
        trigger("an orc", function(m, line) send(tostring(line:replace("x"))) end)"#,
    );
    let (shown, heard) = looked(&mut engine, "an orc is here", false);
    // What another trigger replaced is not replaced again.
    assert_eq!(shown.as_deref(), Some("an pink orc is HERE"));
    assert_eq!(heard, Heard::Instead("an pink orc is HERE".into()));
    assert_eq!(engine.take_actions(), [send("false")]);
    // What matched after it is still found: "is", in green.
    let mut line = Line::default();
    "an orc is here"
        .chars()
        .for_each(|ch| line.push(ch, Style::default()));
    let shown = engine.on_styled_line(&line, false).unwrap();
    let green: Vec<&str> = (shown.spans.iter())
        .filter(|span| span.style.fg == Color::Indexed(2))
        .map(|span| span.text.as_str())
        .collect();
    assert_eq!(green, ["is"]);
}

#[test]
fn a_trigger_is_for_prompts_or_for_the_rest() {
    let mut engine = engine(
        r#"trigger("^x", function(m, line) send(`any {line.prompt}`) end)
        trigger("^x", function() send("prompt") end, {prompt = true})
        trigger("^x", function() send("line") end, {prompt = false})"#,
    );
    looked(&mut engine, "x", false);
    assert_eq!(engine.take_actions(), ["any false", "line"].map(send));
    looked(&mut engine, "x", true);
    assert_eq!(engine.take_actions(), ["any true", "prompt"].map(send));
    engine.exec("t", r#"alias("x", function() end, {prompt = true})"#);
    let actions = engine.take_actions();
    assert!(error_text(&actions).contains("there is no option prompt here"));
}

/// A line is not its text: taken for it, the error says what to use.
#[test]
fn a_line_is_not_the_text_it_says() {
    let mut engine = engine(r#"trigger("^a", function(m, line) kept = line end)"#);
    engine.on_line("an orc");
    for (code, use_) in [
        ("echo(kept)", "use line.text"),
        ("speak(kept)", "use line.text"),
        ("notify(kept)", "use line.text"),
        ("log(kept)", "use line.text"),
        ("send(kept)", "use line.text"),
        ("expand(kept)", "use line.text"),
        (r#"panels.add("P", kept)"#, "use line.text"),
        (r#"panels.set("P", kept)"#, "use line.text"),
        (r#"channels.say("c", kept)"#, "use line.text"),
        (r#"echo("> " .. kept)"#, "use line.text"),
        (r#"echo(kept .. " <")"#, "use line.text"),
        ("echo(`{kept}`)", "use line.text"),
        ("echo(tostring(kept))", "use line.text"),
        ("echo(tostring(#kept))", "use line.text"),
        (r#"kept:match("orc")"#, "use line.text:match"),
        ("kept:upper()", "use line.text:upper"),
    ] {
        engine.exec("t", code);
        let actions = engine.take_actions();
        assert!(error_text(&actions).contains(use_), "{code}: {actions:?}");
    }
    engine.exec(
        "t",
        r#"echo(`{kept.text} {kept.text:match("%a+")} {#kept.text}`)"#,
    );
    assert_eq!(engine.take_actions(), [Action::Echo("an orc an 6".into())]);
}

/// What is done with a line is done while it is looked at: after, it says
/// so; what it says can still be asked for.
#[test]
fn a_line_kept_is_over() {
    let mut engine = engine(r#"trigger("^a", function(m, line) kept = line end)"#);
    engine.on_line("a line");
    for code in [
        "kept:hide()",
        "kept:mute()",
        "kept:read('x')",
        "kept:paint('red')",
        "kept:replace('x')",
        "kept:to_panel('P')",
        "local _ = kept.spans",
    ] {
        engine.exec("t", code);
        let actions = engine.take_actions();
        assert!(
            error_text(&actions).contains("is for the line a trigger is looking at"),
            "{code}: {actions:?}"
        );
        // Nor while another is looked at.
        engine.exec(
            "t",
            &format!("other = trigger('^b', function() {code} end)"),
        );
        engine.on_line("b line");
        engine.exec("t", "other:remove()");
        let actions = engine.take_actions();
        assert!(
            error_text(&actions).contains("line:"),
            "{code}: {actions:?}"
        );
    }
    engine.exec("t", "send(kept.text .. tostring(kept.prompt))");
    assert_eq!(engine.take_actions(), [send("a linefalse")]);
    engine.exec("t", "kept.hidden = true");
    assert!(!engine.take_actions().is_empty());
    engine.exec("t", "send(kept.txt)");
    assert!(error_text(&engine.take_actions()).contains("there is no line.txt; there are text"));
}

/// What `gsub` returns, the text and how many times it replaced, is given
/// as it comes to whatever says a text.
#[test]
fn what_gsub_returns_is_given_as_it_comes() {
    let mut engine = engine("");
    engine.exec(
        "t",
        r#"local text = "an orc"
        echo(text:gsub("orc", "elf"))
        speak(text:gsub("orc", "elf"))
        notify(text:gsub("orc", "elf"))
        panels.add("p", text:gsub("orc", "elf"))
        channels.say("c", text:gsub("orc", "elf"))"#,
    );
    let actions = engine.take_actions();
    assert_eq!(actions.len(), 5, "{actions:?}");
    for action in &actions {
        assert!(!matches!(action, Action::Error(_)), "{action:?}");
    }
}

/// What matched is made a link, in the line as it is shown, in place of one
/// there was over it.
#[test]
fn a_part_of_a_line_is_made_a_link() {
    let mut engine = engine(
        r#"trigger("north", function(m, line) echo(tostring(line:link("n", {hint = "Go north"}))) end)
        trigger("An", function(m, line) line:replace("A big") end)"#,
    );
    let mut line = Line::default();
    "An exit north"
        .chars()
        .for_each(|ch| line.push(ch, Style::default()));
    let shown = engine.on_styled_line(&line, false).unwrap();
    assert_eq!(shown.text(), "A big exit north");
    let link = &shown.links[0];
    assert_eq!(&shown.text()[link.range.clone()], "north");
    assert_eq!(link.target, muddie_core::LinkTarget::Send("n".into()));
    assert_eq!((link.hint.as_str(), shown.links.len()), ("Go north", 1));
    let again = engine.on_styled_line(&shown, false).unwrap();
    assert_eq!(again.links.len(), 1);
}

/// A line cut by a trigger keeps what is before; what is after, styled as
/// it came, goes on as a line of its own, which the triggers not yet run
/// leave for it.
#[test]
fn a_line_is_split_after_what_matched() {
    let mut engine = engine(
        r#"trigger("^HP:\\d+> ", function(m, line) assert(line:split()) end, {place = "Prompt"})
        trigger("rat", function() echo("rat seen") end)"#,
    );
    let line = Line {
        spans: vec![
            Span {
                text: "HP:10> ".into(),
                style: Style::default(),
            },
            Span {
                text: "A rat arrives.".into(),
                style: Style {
                    bold: true,
                    ..Style::default()
                },
            },
        ],
        ..Line::default()
    };
    let shown = engine.on_styled_line(&line, false).unwrap();
    assert_eq!(shown.text(), "HP:10> ");
    let actions = engine.take_actions();
    let Some(Action::Split(rest)) = actions.first() else {
        panic!("{actions:?}");
    };
    assert_eq!(rest.text(), "A rat arrives.");
    assert!(rest.spans[0].style.bold);
    assert!(
        !actions.contains(&Action::Echo("rat seen".into())),
        "{actions:?}"
    );
    // The rest, as its own line, is matched as any.
    engine.on_styled_line(rest, false);
    assert_eq!(engine.take_actions(), [Action::Echo("rat seen".into())]);
}

/// A line is cut after so many bytes of it, as it is now, as a plugin that
/// knows where its prompt ends: not within what a trigger replaced.
#[test]
fn a_line_is_split_after_a_length() {
    let mut engine = engine(
        r#"trigger("^Pv:\\d+> ", function(m, line)
            line:replace("P> ")
            echo(tostring(line:split(1)) .. " " .. tostring(line:split(3)))
        end, {place = "Prompt"})"#,
    );
    let line = Line {
        spans: vec![Span {
            text: "Pv:10> Un orco llega.".into(),
            style: Style::default(),
        }],
        ..Line::default()
    };
    let shown = engine.on_styled_line(&line, false).unwrap();
    assert_eq!(shown.text(), "P> ");
    let actions = engine.take_actions();
    assert_eq!(
        actions.first(),
        Some(&Action::Echo("false true".into())),
        "{actions:?}"
    );
    assert!(
        matches!(actions.get(1), Some(Action::Split(rest)) if rest.text() == "Un orco llega."),
        "{actions:?}"
    );
}

/// A cut where no character starts, with nothing before it, or across
/// what a later trigger replaced, never breaks a line nor gives it back
/// whole: it is refused, or put after what was put there.
#[test]
fn a_line_is_never_split_where_it_cannot_be() {
    let line = |text: &str| Line {
        spans: vec![Span {
            text: text.into(),
            style: Style::default(),
        }],
        ..Line::default()
    };
    let mut engine =
        engine(r#"trigger("^", function(m, l) echo(`{l:split(1)} {l:split(0)} {l:split()}`) end)"#);
    // Within ñ, at nothing, after an empty match.
    let shown = engine.on_styled_line(&line("ñandú corre"), false).unwrap();
    assert_eq!(shown.text(), "ñandú corre");
    assert_eq!(
        engine.take_actions(),
        [Action::Echo("false false false".into())]
    );
    // Cut, then replaced across the cut: after what was put there.
    let mut engine = super::engine(
        r#"trigger("^ab", function(m, l) l:split() end, {place = "First"})
        trigger("bcd", function(m, l) l:replace("ññññ") end)"#,
    );
    let shown = engine.on_styled_line(&line("abcdef"), false).unwrap();
    assert_eq!(shown.text(), "aññññ");
    let actions = engine.take_actions();
    assert!(
        matches!(actions.first(), Some(Action::Split(rest)) if rest.text() == "ef"),
        "{actions:?}"
    );
}
