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
    assert_eq!(tools.len(), 23);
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
