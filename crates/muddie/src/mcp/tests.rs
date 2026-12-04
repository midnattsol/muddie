use super::*;

fn message(method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params})
}

#[test]
fn mcp_is_spoken_as_clients_expect() {
    let door = std::env::temp_dir().join(format!("muddie-no-door-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&door);
    let started = answer(
        &message("initialize", json!({"protocolVersion": "2025-06-18"})),
        &door,
    )
    .unwrap();
    assert_eq!(started["id"], 7);
    assert_eq!(started["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(started["result"]["serverInfo"]["name"], "muddie");
    // A notification has no answer.
    let told = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    assert_eq!(answer(&told, &door), None);
    let listed = answer(&message("tools/list", json!({})), &door).unwrap();
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 25);
    // One way to do each thing, named alike.
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let ending = name.rsplit('_').next().unwrap();
        assert!(
            ["list", "get", "set", "remove", "run"].contains(&ending),
            "{name}"
        );
    }
    // The reference it gives is this Muddie's.
    assert!(reference("scripting").unwrap().contains("muddie."));
    assert!(reference("types").unwrap().contains("declare"));
    for tool in tools {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert!(
            tool["description"]
                .as_str()
                .is_some_and(|said| !said.is_empty())
        );
    }
    let unknown = answer(&message("resources/list", json!({})), &door).unwrap();
    assert_eq!(unknown["error"]["code"], -32601);
    // With Muddie closed, or not letting it, the AI is told how.
    let call = json!({"name": "settings_get", "arguments": {}});
    let refused = answer(&message("tools/call", call), &door).unwrap();
    assert_eq!(refused["result"]["isError"], true);
    let said = refused["result"]["content"][0]["text"].as_str().unwrap();
    assert!(said.contains("Let an AI set up Muddie"), "{said}");
}

/// Each tool is listed, done by the window, and in both tables of the
/// manual; and every argument says what it is.
#[test]
fn tools_are_listed_done_and_told_alike() {
    let done = include_str!("../app/mcp_tools.rs");
    let manuals = [
        include_str!("../../../../docs/ai.md"),
        include_str!("../../../../docs/ai.es.md"),
    ];
    let all = tools();
    let names: Vec<&str> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    for tool in all.as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        assert!(
            done.contains(&format!("\"{name}\" =>")),
            "{name} is not done"
        );
        for manual in manuals {
            assert!(
                manual.contains(&format!("`{name}`")),
                "{name} is not in a manual"
            );
        }
        for (key, property) in tool["inputSchema"]["properties"].as_object().unwrap() {
            assert!(property["description"].is_string(), "{name}: {key}");
        }
    }
    // And no tool there is not in the tables.
    for manual in manuals {
        for row in manual.lines().filter(|line| line.starts_with('|')) {
            for named in row
                .split('`')
                .skip(1)
                .step_by(2)
                .filter(|word| word.contains('_'))
            {
                assert!(names.contains(&named), "{named} is no tool");
            }
        }
    }
}

/// What a tool is given is checked as its schema says, before anything
/// is asked of Muddie.
#[test]
fn arguments_are_checked_as_the_schema_says() {
    assert!(
        check("variable_set", &json!({"name": "hp"}))
            .unwrap_err()
            .contains("needs value")
    );
    assert!(check("variable_set", &json!({"name": "hp", "value": null})).is_ok());
    assert!(check("plugin_setting_set", &json!({"name": "P", "setting": "s"})).is_err());
    assert!(
        check("shortcut_set", &json!({"name": "x"}))
            .unwrap_err()
            .contains("needs keys")
    );
    assert!(check("shortcut_set", &json!({"name": "x", "keys": "f5"})).is_err());
    assert!(check("shortcut_set", &json!({"name": "x", "keys": [5]})).is_err());
    assert!(check("shortcut_set", &json!({"name": "x", "keys": []})).is_ok());
    assert!(
        check(
            "rule_get",
            &json!({"kind": "trigger", "name": "a", "folder": 123})
        )
        .is_err()
    );
    assert!(check("rules_list", &json!({"kind": 123})).is_err());
    assert!(
        check("rules_list", &json!({"kind": "spell"}))
            .unwrap_err()
            .contains("one of")
    );
    assert!(check("rules_list", &json!({})).is_ok());
    assert!(check("settings_get", &Value::Null).is_ok());
    assert!(
        check("settings_get", &json!({"extra": 1}))
            .unwrap_err()
            .contains("no argument extra")
    );
    assert!(
        check("nothing_set", &json!({}))
            .unwrap_err()
            .contains("no tool")
    );
    // Refused as JSON-RPC says, without asking Muddie.
    let door =
        std::env::temp_dir().join(format!("muddie-no-door-check-{}.json", std::process::id()));
    let call = json!({"name": "variable_set", "arguments": {"name": "hp"}});
    let refused = answer(&message("tools/call", call), &door).unwrap();
    assert_eq!(refused["error"]["code"], -32602);
}

/// A version of MCP not known here is answered with the newest known; a
/// line too long, or not text, is passed over whole.
#[test]
fn versions_are_agreed_and_lines_are_bounded() {
    let door = std::env::temp_dir().join("muddie-no-door-versions.json");
    let asked = |version: &str| {
        let started = answer(
            &message("initialize", json!({"protocolVersion": version})),
            &door,
        )
        .unwrap();
        started["result"]["protocolVersion"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(asked("2024-11-05"), "2024-11-05");
    assert_eq!(asked("1999-01-01"), VERSIONS[0]);
    let mut long = vec![b'x'; LONGEST + 10];
    long.extend_from_slice(b"\n{\"a\": 1}\n\xff\n");
    let mut input = std::io::Cursor::new(long);
    assert_eq!(next_line(&mut input), Some(None));
    assert_eq!(next_line(&mut input), Some(Some("{\"a\": 1}\n".to_owned())));
    assert_eq!(next_line(&mut input), Some(None));
    assert_eq!(next_line(&mut input), None);
}

/// A long list is given a page at a time, saying where the rest starts;
/// the reference, in the interface's language where it is written in it.
#[test]
fn long_lists_come_in_pages_and_the_reference_in_the_language() {
    let listed: Vec<String> = (1..=450).map(|at| format!("line {at}")).collect();
    let listed = listed.join("\n");
    let first = page(&listed, None, PAGE);
    assert_eq!(first.lines().count(), PAGE + 1);
    assert!(
        first.ends_with("(Lines 1 to 200 of 450: the rest from 201.)"),
        "{first}"
    );
    let last = page(&listed, Some(401), PAGE);
    assert!(
        last.starts_with("line 401\n") && last.ends_with("(Lines 401 to 450 of 450.)"),
        "{last}"
    );
    assert_eq!(page("a\nb", None, PAGE), "a\nb");
    assert_eq!(
        page(&listed, Some(451), PAGE),
        "(There are 450 lines: none from 451.)"
    );
    // One line too long to give whole is cut, said; the next page goes on.
    let long = format!("{}\nshort", "x".repeat(MOST_BYTES + 10));
    let first = page(&long, None, PAGE);
    assert!(
        first.len() < MOST_BYTES + 200 && first.contains("goes on for 10 bytes more"),
        "{}",
        &first[first.len() - 120..]
    );
    assert!(
        first.ends_with("the rest from 2.)"),
        "{}",
        &first[first.len() - 80..]
    );
    let err = check("rules_list", &json!({"from": 0})).unwrap_err();
    assert!(err.contains("an integer >= 1"), "{err}");
    // What changes is marked so, what only reads is not.
    for tool in tools().as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        let reads = name.ends_with("_list") || name.ends_with("_get");
        assert_eq!(tool["annotations"]["readOnlyHint"], reads, "{name}");
        assert_eq!(tool["annotations"]["destructiveHint"], !reads, "{name}");
    }
    assert!(check("rules_list", &json!({"from": 3})).is_ok());
    muddie_script::set_interface_language("es");
    assert!(
        reference("scripting")
            .unwrap()
            .starts_with("# Referencia de scripts")
    );
    assert_ne!(
        reference("scripting"),
        Some(include_str!("../../../../docs/scripting.md"))
    );
    muddie_script::set_interface_language("en");
    assert_eq!(
        reference("scripting"),
        Some(include_str!("../../../../docs/scripting.md"))
    );
}
