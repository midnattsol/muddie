//! The options of each function, as Muddie takes them, as the definitions
//! for editors type them, and as the manual tells them, in each language:
//! all four the same, so that none can drift from the others.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

const DEFINITIONS: &str = include_str!("../../../../docs/muddie.d.luau");
const MANUALS: [(&str, &str); 2] = [
    (
        "scripting.md",
        include_str!("../../../../docs/scripting.md"),
    ),
    (
        "scripting.es.md",
        include_str!("../../../../docs/scripting.es.md"),
    ),
];

/// Each function that takes options, by its name, called with `OPTS` in
/// their place; and the type of the table it is a member of, if it is.
const PROBES: [(&str, Option<&str>, &str); 20] = [
    ("trigger", None, r#"trigger("x", function() end, OPTS)"#),
    ("alias", None, r#"alias("x", function() end, OPTS)"#),
    ("macro", None, r#"macro("f5", "x", OPTS)"#),
    ("after", None, r#"after(1, function() end, OPTS)"#),
    ("every", None, r#"every(1, function() end, OPTS)"#),
    ("echo", None, r#"echo("x", OPTS)"#),
    ("speak", None, r#"speak("x", OPTS)"#),
    ("notify", None, r#"notify("x", OPTS)"#),
    ("action", None, r#"action("x", function() end, OPTS)"#),
    ("choose", None, r#"choose({"a"}, function() end, OPTS)"#),
    (
        "panels.add",
        Some("Panels"),
        r#"panels.add("p", "x", OPTS)"#,
    ),
    (
        "channels.say",
        Some("Channels"),
        r#"channels.say("c", "x", OPTS)"#,
    ),
    (
        "channels.open",
        Some("Channels"),
        r#"channels.open("c", OPTS)"#,
    ),
    (
        "sounds.play",
        Some("Sounds"),
        r#"sounds.play("a.wav", OPTS)"#,
    ),
    (
        "gauges.remove",
        Some("Gauges"),
        r#"gauges.remove("g", OPTS)"#,
    ),
    ("map.find", Some("MapTable"), r#"map.find("x", OPTS)"#),
    (
        "map.edit_room",
        Some("MapTable"),
        r#"map.set_room({id = 1, name = "r"}) map.edit_room(1, OPTS)"#,
    ),
    (
        "map.edit_exit",
        Some("MapTable"),
        r#"map.set_room({id = 1, name = "r"}) map.edit_exit(1, "n", OPTS)"#,
    ),
    ("gauges.set", Some("Gauges"), r#"gauges.set("g", OPTS)"#),
    (
        "settings.define",
        Some("PluginSettings"),
        r#"settings.define("s", OPTS)"#,
    ),
];

/// The options Muddie takes, as it says when given one it does not.
fn taken(code: &str) -> BTreeSet<String> {
    let mut engine = engine("");
    engine.exec("t", &code.replace("OPTS", "{__probe = 1}"));
    let actions = engine.take_actions();
    let said = error_text(&actions);
    let (_, there) = (said.split_once("there are ")).unwrap_or_else(|| panic!("{code}: {said}"));
    (there.split([',', ' ']))
        .map(|word| word.trim_matches('.'))
        .filter(|word| !["", "and"].contains(word))
        .map(str::to_owned)
        .collect()
}

/// Where the signature of a function of the definitions is: what is
/// inside its parentheses, and what follows them; none if it is no
/// function there.
fn located(name: &str, of: Option<&str>) -> Option<(String, String)> {
    let (text, start) = match of {
        None => (DEFINITIONS, format!("declare function {name}(")),
        Some(table) => {
            // The type, on one line or over several.
            let block = DEFINITIONS.find(&format!("type {table} = {{"))?;
            let rest = &DEFINITIONS[block..];
            let end = match rest.lines().next().is_some_and(|line| line.ends_with('{')) {
                true => rest.find("\n}").unwrap_or(rest.len()),
                false => rest.find('\n').unwrap_or(rest.len()),
            };
            (
                &rest[..end],
                format!("{}: (", name.rsplit('.').next().unwrap()),
            )
        }
    };
    let from = (text.match_indices(&start))
        .map(|(at, _)| at)
        .find(|&at| at == 0 || text[..at].ends_with([' ', '{', '\n']))?;
    let text = &text[from + start.len() - 1..];
    let mut deep = 0;
    for (at, ch) in text.char_indices() {
        match ch {
            '(' | '{' => deep += 1,
            ')' | '}' => {
                deep -= 1;
                if deep == 0 {
                    return Some((text[1..at].to_owned(), text[at + 1..].to_owned()));
                }
            }
            _ => {}
        }
    }
    None
}

/// What is inside the parentheses of a signature of the definitions.
fn signature(name: &str, of: Option<&str>) -> String {
    located(name, of)
        .unwrap_or_else(|| panic!("no signature of {name}"))
        .0
}

/// The keys of a table type: written there, or of a type by its name.
fn keys_of(what: &str, named: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    let what = what.trim().trim_end_matches('?').trim();
    let what = what.trim_start_matches('(').trim_end_matches(')').trim();
    if let Some(inner) = what.strip_prefix('{') {
        let inner = inner.trim_end_matches('}');
        let mut keys = BTreeSet::new();
        let (mut deep, mut start) = (0, 0);
        for (at, ch) in inner.char_indices() {
            match ch {
                '(' | '{' => deep += 1,
                ')' | '}' => deep -= 1,
                ',' if deep == 0 => {
                    keys.extend(key(&inner[start..at]));
                    start = at + 1;
                }
                _ => {}
            }
        }
        keys.extend(key(&inner[start..]));
        return keys;
    }
    named
        .get(what)
        .cloned()
        .unwrap_or_else(|| panic!("no type {what}"))
}

fn key(member: &str) -> Option<String> {
    let (name, _) = member.trim().split_once(':')?;
    let name = name.trim();
    name.chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        .then(|| name.to_owned())
}

/// The keys of each type written as a table over several lines.
fn named_types() -> BTreeMap<String, BTreeSet<String>> {
    let mut types: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut inside: Option<String> = None;
    for line in DEFINITIONS.lines() {
        if let Some(rest) = line.strip_prefix("type ") {
            let (name, what) = rest.split_once(" = ").unwrap();
            match what {
                "{" => inside = Some(name.to_owned()),
                what if what.starts_with('{') => {
                    let keys = keys_of(what, &BTreeMap::new());
                    types.insert(name.to_owned(), keys);
                }
                _ => {}
            }
        } else if line.starts_with('}') {
            inside = None;
        } else if let (Some(name), Some(member)) = (&inside, line.strip_prefix("    ")) {
            types.entry(name.clone()).or_default().extend(key(member));
        }
    }
    types
}

/// The options the definitions type: the table its last argument is.
fn typed(
    name: &str,
    of: Option<&str>,
    named: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<String> {
    let signature = signature(name, of);
    let (mut deep, mut last) = (0, 0);
    for (at, ch) in signature.char_indices() {
        match ch {
            '(' | '{' => deep += 1,
            ')' | '}' => deep -= 1,
            ',' if deep == 0 => last = at + 1,
            _ => {}
        }
    }
    let (_, what) = signature[last..]
        .split_once(':')
        .unwrap_or_else(|| panic!("{name}"));
    keys_of(what, named)
}

/// The options the manual tells: the words in code of the Options of the
/// part about the function, as `place` or `map = true`; or of its
/// Parameters, where the table is the function's own subject, as a gauge,
/// changes or a spec. Not its parameters' own names, nor what links
/// elsewhere.
fn told(manual: &str, name: &str) -> BTreeSet<String> {
    let lines: Vec<&str> = manual.lines().collect();
    let heading = (lines.iter())
        .position(|line| line.starts_with('#') && line.contains(&format!("`{name}(")))
        .unwrap_or_else(|| panic!("no heading of {name}"));
    let header = lines[heading];
    let at = header.find(&format!("`{name}(")).unwrap() + name.len() + 2;
    let own: BTreeSet<&str> = header[at..]
        .split(')')
        .next()
        .unwrap()
        .split(',')
        .map(str::trim)
        .collect();
    let subject = header[at..]
        .split(')')
        .next()
        .unwrap()
        .rsplit(',')
        .next()
        .unwrap()
        .trim()
        != "options";
    let mut words = BTreeSet::new();
    let mut taking = false;
    for line in lines.iter().skip(heading + 1) {
        if line.starts_with('#') {
            break;
        }
        if line.starts_with("**") {
            let heads: &[&str] = match subject {
                true => &["**Parameters:**", "**Parámetros:**"],
                false => &["**Options:**", "**Opciones:**"],
            };
            taking = heads.iter().any(|said| line.starts_with(said));
        }
        if !taking {
            continue;
        }
        let parts: Vec<&str> = line.split('`').collect();
        for (at, part) in parts.iter().enumerate() {
            let linked = at > 0 && parts[at - 1].ends_with('[');
            // `map = true` tells `map`.
            let word = part.split(" =").next().unwrap_or_default().trim();
            let plain =
                !word.is_empty() && word.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_');
            let not_option = ["true", "false", "nil"].contains(&word) || own.contains(word);
            if at % 2 == 1 && plain && !linked && !not_option {
                words.insert(word.to_owned());
            }
        }
    }
    words
}

#[test]
fn the_options_of_each_function_are_the_same_everywhere() {
    let named = named_types();
    let mut wrong = Vec::new();
    for (name, of, code) in PROBES {
        let taken = taken(code);
        let typed = typed(name, of, &named);
        if typed != taken {
            wrong.push(format!("{name}: typed {typed:?}, taken {taken:?}"));
        }
        for (manual, text) in MANUALS {
            let told = told(text, name);
            if told != taken {
                wrong.push(format!("{name}: {manual} tells {told:?}, taken {taken:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// What each function the definitions declare gives back, after its
/// signature: `()` for nothing; none if it is no function.
fn returned(name: &str, of: Option<&str>) -> Option<String> {
    let (_, after) = located(name, of)?;
    let rest = after.trim_start();
    let rest = rest
        .strip_prefix("->")
        .or_else(|| rest.strip_prefix(':'))?
        .trim_start();
    let mut deep = 0;
    for (at, ch) in rest.char_indices() {
        match ch {
            '(' | '{' => deep += 1,
            ')' | '}' if deep > 0 => {
                deep -= 1;
                // Nothing, unless it is a function, as `() -> Line?`.
                let function = rest[at + 1..].trim_start().starts_with("->");
                if deep == 0 && rest[..=at] == *"()" && !function {
                    return Some("()".to_owned());
                }
            }
            ',' | '\n' | '}' if deep == 0 => return Some(rest[..at].trim().to_owned()),
            _ => {}
        }
    }
    Some(rest.trim().to_owned())
}

/// What the manual says it gives back, of the part about one function
/// alone: whether it says nothing.
fn says_nothing(manual: &str, name: &str) -> Option<bool> {
    let lines: Vec<&str> = manual.lines().collect();
    let heading = lines.iter().position(|line| {
        line.starts_with('#')
            && line.contains(&format!("`{name}("))
            && line.matches("`").count() == 2
    })?;
    let returns = (lines.iter().skip(heading + 1))
        .take_while(|line| !line.starts_with('#'))
        .find(|line| line.starts_with("**Returns:**") || line.starts_with("**Devuelve:**"))?;
    let said = returns.split_once(":**").map(|(_, said)| said.trim())?;
    Some(said.starts_with("nothing") || said.starts_with("nada"))
}

#[test]
fn what_each_function_gives_back_is_the_same_everywhere() {
    let mut wrong = Vec::new();
    let mut checked = 0;
    let globals = (DEFINITIONS.lines())
        .filter_map(|line| line.strip_prefix("declare function "))
        .map(|line| (line.split('(').next().unwrap().to_owned(), None));
    let tables: Vec<(String, String)> = (DEFINITIONS.lines())
        .filter_map(|line| line.strip_prefix("declare "))
        .filter(|line| !line.starts_with("function "))
        .filter_map(|line| line.split_once(": "))
        .map(|(table, what)| (table.to_owned(), what.trim().to_owned()))
        .filter(|(_, what)| what.chars().next().is_some_and(char::is_uppercase))
        .collect();
    let named = named_types();
    let members = tables.iter().flat_map(|(table, what)| {
        let all = named.get(what).cloned().unwrap_or_default();
        all.into_iter()
            .map(move |member| (format!("{table}.{member}"), Some(what.clone())))
    });
    for (name, of) in globals.chain(members) {
        let Some(typed) = returned(&name, of.as_deref()) else {
            continue;
        };
        for (manual, text) in MANUALS {
            let Some(nothing) = says_nothing(text, &name) else {
                continue;
            };
            checked += 1;
            if nothing != (typed == "()") {
                wrong.push(format!(
                    "{name}: {manual} says nothing is {nothing}, typed {typed}"
                ));
            }
        }
    }
    assert!(checked > 60, "only {checked} checked");
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
