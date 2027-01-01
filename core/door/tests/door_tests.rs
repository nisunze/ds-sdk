//! The wire: a call, an answer and an envelope as they are written and read.

use ds_core_door::{Args, Class, Envelope, ErrorBody, Invocation};
use serde_json::{Value, json};

#[test]
fn an_invocation_defaults_its_args_and_confirm() {
    let invocation: Invocation =
        serde_json::from_value(json!({ "command": "catalog.list" })).unwrap();
    assert_eq!(invocation, Invocation::new("catalog.list", Args::new()));
    assert_eq!(
        serde_json::to_value(&invocation).unwrap(),
        json!({ "command": "catalog.list", "args": {} })
    );
    let confirmed: Invocation = serde_json::from_value(
        json!({ "command": "example.run", "args": { "a": 1 }, "confirm": true }),
    )
    .unwrap();
    assert!(confirmed.confirm);
    // One call may ask for its answer in a language of its own.
    let asked: Invocation =
        serde_json::from_value(json!({ "command": "catalog.list", "language": "fr" })).unwrap();
    assert_eq!(asked.language.as_deref(), Some("fr"));
    assert_eq!(
        serde_json::to_value(&asked).unwrap(),
        json!({ "command": "catalog.list", "args": {}, "language": "fr" })
    );
}

#[test]
fn the_envelope_matches_the_contract_examples() {
    let ok = json!({ "status": "ok", "language": "fr", "command": "example.run", "data": {},
                     "more": { "command": "example.run", "args": {} } });
    let envelope: Envelope = serde_json::from_value(ok.clone()).unwrap();
    assert_eq!(envelope.exit_code(), 0);
    assert_eq!(envelope.language(), "fr");
    assert_eq!(serde_json::to_value(&envelope).unwrap(), ok);

    let complete = Envelope::ok("example.run", json!([1])).said_in("en");
    assert_eq!(
        serde_json::to_value(&complete).unwrap(),
        json!({ "status": "ok", "language": "en", "command": "example.run", "data": [1] })
    );
    // The same answer said to be in another language changes nothing else.
    assert_eq!(
        serde_json::to_value(complete.said_in("fr")).unwrap(),
        json!({ "status": "ok", "language": "fr", "command": "example.run", "data": [1] })
    );

    let error = json!({ "status": "error", "language": "en", "command": "example.run",
        "error": { "class": "invalid_input", "code": "invalid_arguments", "message": "One sentence.",
                   "remedy": "What to do.", "next": [ { "command": "catalog.describe", "args": {} } ], "detail": {} } });
    let envelope: Envelope = serde_json::from_value(error.clone()).unwrap();
    assert_eq!(envelope.exit_code(), 2);
    assert_eq!(envelope.command(), "example.run");
    assert_eq!(serde_json::to_value(&envelope).unwrap(), error);
}

#[test]
fn envelope_readers_tolerate_unknown_members_and_refuse_an_unknown_status() {
    let newer = json!({ "status": "error", "command": "x.y", "trace": "t",
        "error": { "class": "conflict", "code": "moved", "message": "M.", "hint": 1 } });
    let envelope: Envelope = serde_json::from_value(newer).unwrap();
    assert_eq!(
        envelope,
        // An answer that does not say its language is read as English.
        Envelope::error("x.y", ErrorBody {
            class: Class::Conflict,
            code: "moved".to_owned(),
            message: "M.".to_owned(),
            ..Default::default()
        }).said_in("en")
    );
    assert!(
        serde_json::from_value::<Envelope>(json!({ "status": "maybe", "command": "x.y" })).is_err()
    );
}

#[test]
fn each_class_has_its_exit_code() {
    let table = [
        (Class::Internal, "internal", 1),
        (Class::InvalidInput, "invalid_input", 2),
        (Class::Unavailable, "unavailable", 3),
        (Class::Unauthorized, "unauthorized", 4),
        (Class::Conflict, "conflict", 5),
        (Class::Failed, "failed", 6),
    ];
    for (class, name, code) in table {
        assert_eq!(serde_json::to_value(class).unwrap(), json!(name));
        assert_eq!(class.exit_code(), code);
    }
}

#[test]
fn a_module_answer_reads_and_writes_the_binding_shapes() {
    use ds_core_door::{Answer, ModuleAnswer, Refusal, Reply};
    let data: ModuleAnswer = serde_json::from_value(json!({ "data": { "n": 1 } })).unwrap();
    assert_eq!(Answer::from(data), Ok(Reply::data(json!({ "n": 1 }))));
    let more: ModuleAnswer =
        serde_json::from_value(json!({ "data": [], "more": { "command": "x.y", "args": {} } }))
            .unwrap();
    assert_eq!(Answer::from(more).unwrap().more.unwrap().command, "x.y");
    // A download's answer, its request that keeps the body as a file, and
    // what the part is handed of it; a request that keeps none writes no
    // such member.
    let downloaded: ModuleAnswer =
        serde_json::from_value(json!({ "downloaded": { "digest": "d1" } })).unwrap();
    let reply = Answer::from(downloaded).unwrap();
    assert_eq!(reply.downloaded.as_ref().unwrap().digest, "d1");
    assert_eq!(
        serde_json::to_value(ModuleAnswer::from(Ok(reply))).unwrap(),
        json!({ "downloaded": { "digest": "d1" } })
    );
    let need: ds_core_door::HttpNeed = serde_json::from_value(
        json!({ "method": "GET", "url": "https://x.example/f", "save_blob": { "limit": 9 } }),
    )
    .unwrap();
    assert_eq!(need.save_blob.as_ref().unwrap().limit, 9);
    assert!(need.save_blob.as_ref().unwrap().digest.is_none());
    let plain: ds_core_door::HttpNeed =
        serde_json::from_value(json!({ "method": "GET", "url": "https://x.example/f" })).unwrap();
    assert!(!serde_json::to_string(&plain).unwrap().contains("save_blob"));
    let answered = ds_core_door::HttpAnswered {
        status: 200,
        saved: Some(ds_core_door::Saved {
            digest: "d1".to_owned(),
            size: 3,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(&answered).unwrap(),
        json!({ "status": 200, "body": "", "saved": { "digest": "d1", "size": 3 } })
    );
    let held = ds_core_door::HeldBlob {
        state: "absent".to_owned(),
        reference: Some("objects/a".to_owned()),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(&held).unwrap(),
        json!({ "digest": "", "held": false, "state": "absent", "ref": "objects/a" })
    );
    // A file the part made travels in its answer, and an answer that made
    // none writes no such member.
    let made = json!({ "data": {}, "made": [{ "base64": "aGk=", "media_type": "text/plain", "name": "hi.txt" }] });
    let reply =
        Answer::from(serde_json::from_value::<ModuleAnswer>(made.clone()).unwrap()).unwrap();
    assert_eq!(reply.made[0].base64, "aGk=");
    assert_eq!(reply.made[0].name, "hi.txt");
    assert_eq!(
        serde_json::to_value(ModuleAnswer::from(Ok(reply))).unwrap(),
        made
    );
    assert_eq!(
        serde_json::to_value(ModuleAnswer::from(Ok(Reply::data(json!({}))))).unwrap(),
        json!({ "data": {} })
    );
    let refused: ModuleAnswer = serde_json::from_value(json!({
        "refusal": { "code": "too_late", "message": "M.", "detail": { "a": 1 },
                     "next": [{ "command": "x.z", "args": {} }] } }))
    .unwrap();
    let refusal = Answer::from(refused).unwrap_err();
    assert_eq!(refusal.code, "too_late");
    assert_eq!(refusal.next[0].command, "x.z");
    assert_eq!(
        serde_json::to_value(ModuleAnswer::from(Err::<Reply, _>(Refusal::new("c", "M.")))).unwrap(),
        json!({ "refusal": { "code": "c", "message": "M." } })
    );
    for not_an_answer in [
        json!({}),
        json!({ "refusal": { "code": "c" } }),
        json!([1]),
        json!("data"),
    ] {
        assert!(
            serde_json::from_value::<ModuleAnswer>(not_an_answer.clone()).is_err(),
            "{not_an_answer}"
        );
    }
}

#[test]
fn answer_call_runs_the_handler_on_the_call() {
    let seen = std::cell::RefCell::new(Vec::new());
    let bytes = ds_core_door::answer_call(br#"{"command":"x.y","args":{"a":2}}"#, |call| {
        seen.borrow_mut()
            .push((call.command.clone(), call.args.clone()));
        Ok(ds_core_door::Reply::data(json!(true)))
    });
    assert_eq!(bytes, br#"{"data":true}"#);
    assert_eq!(seen.borrow()[0].0, "x.y");
    assert_eq!(seen.borrow()[0].1["a"], 2);
    let unreadable = ds_core_door::answer_call(b"{", |_| panic!("never called"));
    assert!(
        String::from_utf8(unreadable)
            .unwrap()
            .contains(ds_core_door::UNREADABLE_CALL)
    );
}

#[test]
fn a_call_says_how_much_of_a_shared_stream_is_here_only_where_it_reads_one() {
    let call: ds_core_door::ModuleCall = serde_json::from_value(json!({
        "command": "x.y", "args": {},
        "held": { "x.records": { "complete": false },
                  "x.forms": { "complete": true, "pulled_at": 7 } } }))
    .unwrap();
    assert!(!call.held["x.records"].complete);
    assert_eq!(call.held["x.records"].pulled_at, None);
    assert_eq!(call.held["x.forms"].pulled_at, Some(7));
    assert_eq!(
        serde_json::to_value(&call).unwrap()["held"],
        json!({ "x.forms": { "complete": true, "pulled_at": 7 }, "x.records": { "complete": false } })
    );
    let plain: ds_core_door::ModuleCall =
        serde_json::from_value(json!({ "command": "x.y", "args": {} })).unwrap();
    assert!(serde_json::to_value(&plain).unwrap().get("held").is_none());
}

#[test]
fn a_call_and_an_answer_carry_layers_only_when_there_are_some() {
    let call: ds_core_door::ModuleCall = serde_json::from_value(json!({
        "command": "x.y", "args": { "source": "west_abcdef" },
        "layers": { "source": { "layer": "west_abcdef", "name": "West",
                                "geojson": { "type": "FeatureCollection", "features": [] } } } }))
    .unwrap();
    assert_eq!(call.layers["source"].name, "West");
    let plain: ds_core_door::ModuleCall =
        serde_json::from_value(json!({ "command": "x.y", "args": {} })).unwrap();
    assert_eq!(
        serde_json::to_value(&plain).unwrap(),
        json!({ "command": "x.y", "args": {}, "now": 0, "nonce": "", "language": "" }),
        "a call without layers carries only what every call does"
    );
    let answered: ds_core_door::ModuleAnswer = serde_json::from_value(json!({
        "data": {}, "layers": [{ "name": "Copy", "geojson": { "type": "FeatureCollection", "features": [] },
                                 "style": { "color": "#000000" } }] }))
    .unwrap();
    let reply = ds_core_door::Answer::from(answered).unwrap();
    assert_eq!(reply.layers[0].name, "Copy");
    assert_eq!(reply.layers[0].style, Some(json!({ "color": "#000000" })));
    let bytes = ds_core_door::answer_call(br#"{"command":"x.y"}"#, |_| {
        Ok(ds_core_door::Reply::data(json!(1)))
    });
    assert_eq!(
        bytes, br#"{"data":1}"#,
        "an answer without layers is written as before"
    );
}

#[test]
fn the_deployments_plugin_asks_for_web_requests_and_is_handed_their_answers() {
    let asked: ds_core_door::ModuleAnswer = serde_json::from_value(json!({
        "needs": { "http": [{ "method": "POST", "url": "https://id.example/token",
                              "headers": { "content-type": "application/json" }, "body": "{}" }] } }))
    .unwrap();
    let reply = ds_core_door::Answer::from(asked.clone()).unwrap();
    let needs = reply.needs.unwrap();
    assert_eq!(needs.http[0].method, "POST");
    assert_eq!(needs.http[0].body.as_deref(), Some("{}"));
    assert_eq!(
        ds_core_door::ModuleAnswer::from(ds_core_door::Answer::Ok(ds_core_door::Reply {
            needs: Some(needs),
            ..Default::default()
        })),
        asked,
        "and back"
    );
    let call: ds_core_door::ModuleCall = serde_json::from_value(json!({
        "command": "x.y", "http": [{ "status": 0, "error": "Away." }, { "status": 200, "body": "ok" }] }))
    .unwrap();
    assert_eq!(call.http[0].error.as_deref(), Some("Away."));
    assert_eq!(call.http[1].body, "ok");
    let plain: ds_core_door::ModuleCall =
        serde_json::from_value(json!({ "command": "x.y", "args": {} })).unwrap();
    assert_eq!(
        serde_json::to_value(&plain).unwrap(),
        json!({ "command": "x.y", "args": {}, "now": 0, "nonce": "", "language": "" }),
        "a call without answers carries only what every call does"
    );
}

#[test]
fn a_pull_is_carried_in_the_call_and_answered_with_what_changed() {
    let call: ds_core_door::ModuleCall = serde_json::from_value(json!({
        "command": "deployer.records_pull", "args": { "project": "p1" },
        "pull": { "stream": "forms.records", "cursor": "c1" } }))
    .unwrap();
    let pull = call.pull.clone().unwrap();
    assert_eq!(
        (pull.stream.as_str(), pull.cursor.as_deref()),
        ("forms.records", Some("c1"))
    );
    assert_eq!(
        serde_json::to_value(&call).unwrap()["pull"],
        json!({ "stream": "forms.records", "cursor": "c1" })
    );
    // The first pull of a stream carries no cursor.
    let first: ds_core_door::ModuleCall = serde_json::from_value(json!({
        "command": "deployer.records_pull", "pull": { "stream": "forms.records" } }))
    .unwrap();
    assert_eq!(first.pull.as_ref().unwrap().cursor, None);
    assert_eq!(
        serde_json::to_value(&first).unwrap()["pull"],
        json!({ "stream": "forms.records" })
    );

    // The answer has `pulled` and no `data`.
    let wire = json!({ "pulled": { "ops": [
        { "put": { "key": "a", "value": { "n": 1 } } }, { "delete": { "key": "b" } } ],
        "cursor": "c2", "more": true } });
    let answered: ds_core_door::ModuleAnswer = serde_json::from_value(wire.clone()).unwrap();
    let reply = ds_core_door::Answer::from(answered.clone()).unwrap();
    let pulled = reply.pulled.clone().unwrap();
    assert_eq!(pulled.cursor, "c2");
    assert!(pulled.more && !pulled.reset);
    assert_eq!(pulled.ops[0].put.as_ref().unwrap().value, json!({ "n": 1 }));
    assert_eq!(pulled.ops[1].delete.as_ref().unwrap().key, "b");
    assert_eq!(reply.data, Value::Null);
    assert_eq!(
        ds_core_door::ModuleAnswer::from(ds_core_door::Answer::Ok(reply)),
        answered,
        "and back"
    );
    assert_eq!(serde_json::to_value(&answered).unwrap(), wire);
    // An answer with nothing new, and one that starts from nothing.
    let nothing: ds_core_door::ModuleAnswer =
        serde_json::from_value(json!({ "pulled": { "cursor": "c2" } })).unwrap();
    let nothing = ds_core_door::Answer::from(nothing).unwrap().pulled.unwrap();
    assert!(nothing.ops.is_empty() && !nothing.more && !nothing.reset);
    let reset: ds_core_door::ModuleAnswer =
        serde_json::from_value(json!({ "pulled": { "ops": [], "cursor": "r1", "reset": true } }))
            .unwrap();
    assert!(
        ds_core_door::Answer::from(reset)
            .unwrap()
            .pulled
            .unwrap()
            .reset
    );
    // Without a cursor, or with an operation whose key is not a string, it
    // is not an answer at all.
    for broken in [
        json!({ "pulled": { "ops": [] } }),
        json!({ "pulled": { "ops": [{ "put": { "key": 7, "value": 1 } }], "cursor": "c" } }),
    ] {
        assert!(serde_json::from_value::<ds_core_door::ModuleAnswer>(broken).is_err());
    }
}

#[test]
fn a_call_says_who_is_asking_and_what_they_hold_only_when_there_is_something_to_say() {
    let call: ds_core_door::ModuleCall = serde_json::from_value(json!({
        "command": "example.run", "args": { "project": "p1" },
        "person": { "subject": "s1", "email": "person@example.com" },
        "rights": { "example": ["read", "write"], "*": [] } }))
    .unwrap();
    let person = call.person.clone().unwrap();
    assert_eq!(
        (person.subject.as_str(), person.email.as_str()),
        ("s1", "person@example.com")
    );
    let rights = call.rights.clone().unwrap();
    assert_eq!(rights["example"], ["read", "write"]);
    assert!(rights["*"].is_empty(), "a part on which nothing is held");
    let wire = serde_json::to_value(&call).unwrap();
    assert_eq!(
        wire["person"],
        json!({ "subject": "s1", "email": "person@example.com" })
    );
    assert_eq!(
        wire["rights"],
        json!({ "example": ["read", "write"], "*": [] })
    );
    // Holding nothing is said; not knowing is said by saying nothing.
    let nothing: ds_core_door::ModuleCall =
        serde_json::from_value(json!({ "command": "example.run", "rights": {} })).unwrap();
    assert_eq!(nothing.rights, Some(Default::default()));
    assert_eq!(serde_json::to_value(&nothing).unwrap()["rights"], json!({}));
    let unknown: ds_core_door::ModuleCall =
        serde_json::from_value(json!({ "command": "example.run" })).unwrap();
    assert!(unknown.person.is_none() && unknown.rights.is_none());
    let wire = serde_json::to_value(&unknown).unwrap();
    assert!(wire.get("person").is_none() && wire.get("rights").is_none());
    // A verb a newer core names is carried, not refused.
    let newer: ds_core_door::ModuleCall = serde_json::from_value(
        json!({ "command": "example.run", "rights": { "example": ["read", "annotate"] } }),
    )
    .unwrap();
    assert_eq!(newer.rights.unwrap()["example"][1], "annotate");
}

#[test]
fn a_publish_and_a_settle_travel_in_a_call_and_published_comes_back_as_an_answer() {
    use ds_core_door::{ModuleAnswer, ModuleCall};
    let call: ModuleCall = serde_json::from_value(serde_json::json!({
        "command": "sample.publish", "args": { "project": "p1" },
        "publish": { "stream": "example.notes",
            "commit": { "id": "c1", "ops": [{ "put": { "key": "a", "value": { "n": 2 }, "base": null } }] },
            "published": { "a": null, "b": { "value": { "n": 1 }, "sha256": "s" } } } }))
    .unwrap();
    let publish = call.publish.as_ref().unwrap();
    assert_eq!(publish.commit.id, "c1");
    assert_eq!(publish.published["a"], None);
    assert_eq!(publish.published["b"].as_ref().unwrap().sha256, "s");
    // Written back, a call carries only what it holds.
    let written = serde_json::to_value(&call).unwrap();
    assert!(written.get("settle").is_none() && written.get("pull").is_none());
    let settle: ModuleCall = serde_json::from_value(serde_json::json!({
        "command": "sample.settle", "args": { "project": "p1" }, "settle": { "stream": "example.notes" } }))
    .unwrap();
    assert_eq!(settle.settle.unwrap().stream, "example.notes");

    for (wire, ops) in [
        (serde_json::json!({ "published": {} }), None),
        (
            serde_json::json!({ "published": { "ops": [{ "put": { "key": "a", "value": { "v": 1 } } }] } }),
            Some(1),
        ),
    ] {
        let answer: ModuleAnswer = serde_json::from_value(wire.clone()).unwrap();
        assert!(matches!(answer, ModuleAnswer::Published { .. }), "{wire}");
        let reply = ds_core_door::Answer::from(answer.clone()).unwrap();
        assert_eq!(reply.published.unwrap().ops.map(|ops| ops.len()), ops);
        assert_eq!(
            ModuleAnswer::from(ds_core_door::Answer::from(answer.clone())),
            answer
        );
    }
}

/// A part's `base` of `null` says "there was none" (documents.md): it must
/// reach the core as that, never as no base at all, or a create over a
/// document that is there replaces it.
#[test]
fn a_base_of_null_is_kept_apart_from_no_base_at_all() {
    let answer: ds_core_door::ModuleAnswer = serde_json::from_value(serde_json::json!({
        "data": {}, "commit": [
            { "stream": "notes.items", "put": { "key": "a", "value": 1, "base": null } },
            { "stream": "notes.items", "put": { "key": "b", "value": 2 } },
            { "stream": "notes.items", "delete": { "key": "c", "base": null } },
            { "stream": "notes.items", "delete": { "key": "d" } }
        ] }))
    .unwrap();
    let ds_core_door::ModuleAnswer::Data { commit, .. } = &answer else {
        panic!("a data answer");
    };
    let bases: Vec<Option<serde_json::Value>> = commit
        .iter()
        .map(|op| match (&op.put, &op.delete) {
            (Some(put), None) => put.base.clone(),
            (None, Some(delete)) => delete.base.clone(),
            _ => panic!("one put or one delete"),
        })
        .collect();
    assert_eq!(
        bases,
        [
            Some(serde_json::Value::Null),
            None,
            Some(serde_json::Value::Null),
            None
        ]
    );
    // Written back, each says what it said.
    let again = serde_json::to_value(&answer).unwrap();
    assert_eq!(again["commit"][0]["put"]["base"], serde_json::Value::Null);
    assert!(again["commit"][0]["put"].get("base").is_some());
    assert!(again["commit"][1]["put"].get("base").is_none());
    assert!(again["commit"][2]["delete"].get("base").is_some());
}

/// One home for what the core gives in an answer: a part that hands on an invoked command's answer
/// leaves the core's members out (a part that gave `documents` was refused, part_failed "The part's
/// data has a member documents, which the core gives"), and the core checks the same three.
#[test]
fn an_invoked_answer_is_handed_on_without_what_the_core_gives() {
    let data = json!({"entry": "e", "layers": [], "documents": [{"stream": "s", "key": "k"}], "edited": [], "said": "Made."});
    assert_eq!(ds_core_door::Reply::handed_on(&data).data, json!({"entry": "e", "said": "Made."}));
    assert_eq!(ds_core_door::GIVEN_BY_THE_CORE, ["layers", "documents", "edited"]);
    // What is not an object is handed on as it is.
    assert_eq!(ds_core_door::Reply::handed_on(&Value::Null).data, Value::Null);
}
