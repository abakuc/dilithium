use dilithium::decide;
use serde_json::{json, Value};
fn load() -> Value {
    serde_json::from_str(include_str!("../cmd/dilithium/fleet.json")).unwrap()
}
fn run(op: u32, v: &Value) -> Value {
    serde_json::from_slice(&decide(op, &serde_json::to_vec(v).unwrap())).unwrap()
}
#[test]
fn same_event_set() {
    let mut s = load();
    let expected: Value =
        serde_json::from_str(include_str!("../cmd/dilithium/expected.json")).unwrap();
    assert_eq!(run(0, &s), expected);
    let events = s["events"].as_array_mut().unwrap();
    events.pop();
    events.reverse();
    assert_eq!(run(0, &s), expected);
}
#[test]
fn reject_ambiguous_meter() {
    for (field, value) in [
        ("session", json!("foreign")),
        ("register", json!("other")),
        ("seq", json!(3)),
        ("at", json!("2026-12-01T00:00:00Z")),
        ("wh", json!("99999")),
        ("wh", json!("0133000")),
        ("kind", json!("battery")),
    ] {
        let mut s = load();
        s["events"].as_array_mut().unwrap().pop();
        s["events"][0][field] = value;
        assert!(run(0, &s)["error"].is_string(), "{field}");
    }
    let mut s = load();
    s["events"][2]["wh"] = json!("1");
    assert_eq!(run(0, &s)["error"], "conflicting redelivery");
    s["events"].as_array_mut().unwrap().truncate(1);
    assert_eq!(run(0, &s)["error"], "incomplete");
}
#[test]
fn independent_credit() {
    let mut s = load();
    s["assignment"]["eligible"] = json!(false);
    assert_eq!(run(0, &s)["creditStatus"], "excluded");
    s["assignment"] = Value::Null;
    assert_eq!(run(0, &s)["creditStatus"], "unresolved");
    for (field, v) in [
        ("confirmed", json!(false)),
        ("revision", json!(0)),
        ("from", json!("2026-12-01T00:01:00Z")),
        ("rate", json!("18446744073709551615")),
    ] {
        let mut s = load();
        s["tariffs"][0][field] = v;
        let p = run(0, &s);
        assert_eq!(p["creditStatus"], "unresolved");
        assert_eq!(p["postings"].as_array().unwrap().len(), 1);
    }
    let mut s = load();
    for i in [0, 2] {
        s["events"][i]["wh"] = json!("100001");
    }
    s["tariffs"][0]["rate"] = json!("1");
    assert_eq!(run(0, &s)["creditStatus"], "unresolved");
    for i in [0, 2] {
        s["events"][i]["wh"] = json!("100000");
    }
    assert_eq!(run(0, &s)["postings"], json!([]));
}
#[test]
fn tariff_change_needs_reading() {
    let mut s = load();
    let mut next = s["tariffs"][0].clone();
    let boundary = json!("2026-12-01T02:00:00Z");
    next["from"] = boundary.clone();
    next["rate"] = json!("1800000");
    next["revision"] = json!(2);
    s["tariffs"].as_array_mut().unwrap().push(next);
    assert_eq!(run(0, &s)["creditStatus"], "unresolved");
    s["tariffs"][0]["until"] = boundary.clone();
    assert_eq!(run(0, &s)["creditStatus"], "unresolved");
    let mut middle = s["events"][1].clone();
    middle["id"] = json!("boundary");
    middle["seq"] = json!(2);
    middle["kind"] = json!("meter");
    middle["at"] = boundary;
    middle["wh"] = json!("112000");
    for i in [0, 2] {
        s["events"][i]["seq"] = json!(3);
    }
    s["events"].as_array_mut().unwrap().push(middle);
    let plan = run(0, &s);
    assert_eq!(plan["postings"][1]["amount"], "46200000");
    assert_eq!(plan["scenario"], "session-v1");
}
#[test]
fn capacity_and_forecast() {
    let mut s: Value = serde_json::from_str(include_str!("../examples/schedule.json")).unwrap();
    let plan = run(1, &s);
    assert_eq!(plan["slots"][0]["wh"], 6000);
    assert_eq!(plan["estimatedGbp10"], "11800000000");
    assert_eq!(plan["planningOnly"], true);
    s["required_wh"] = json!(21001);
    assert_eq!(run(1, &s)["error"], "insufficient capacity");
    s["slots"][1]["start"] = s["slots"][0]["start"].clone();
    assert_eq!(run(1, &s)["error"], "invalid window");
}
