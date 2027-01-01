//! Proves that `Manifest::authority` and `Stream::every` are parsed fail-closed
//! by `take_manifest` and enforced by `check_plugin_manifest`.

use ds_core_door_manifest::{
    Authority, Manifest, STREAM_EVERY_MAX, STREAM_EVERY_MIN, Verb, check_plugin_manifest,
    take_manifest,
};
use serde_json::{Value, json};

fn publish_manifest() -> Value {
    json!({
        "plugin": "fleet",
        "namespaces": ["fleet"],
        "authority": "software:example:write",
        "commands": [
            {
                "id": "fleet.publish",
                "summary": "Publish status.",
                "purpose": "Publishes this machine's status.",
                "arguments": { "type": "object", "properties": {} },
                "output": "{}.",
                "effect": "write_local",
                "confirmation": "none",
                "authority": "software:example:write",
                "writes": ["fleet.machines"]
            }
        ],
        "streams": [
            {
                "id": "fleet.machines",
                "part": "fleet",
                "label": "Machines",
                "scope": "deployment",
                "prepare": "fleet.publish",
                "every": 55
            }
        ]
    })
}

fn faults(value: Value) -> Vec<String> {
    let manifest: Manifest = serde_json::from_value(value).unwrap();
    match check_plugin_manifest(&manifest) {
        Ok(()) => Vec::new(),
        Err(refused) => refused
            .faults
            .into_iter()
            .map(|f| format!("{}: {}", f.at, f.fault))
            .collect(),
    }
}

#[test]
fn manifest_authority_accepts_software_signed_in_and_none() {
    for (raw, expected) in [
        (
            "software:example:write",
            Authority::Software {
                part: "example".to_owned(),
                verb: Verb::Write,
            },
        ),
        (
            "software:governance.ops:read",
            Authority::Software {
                part: "governance.ops".to_owned(),
                verb: Verb::Read,
            },
        ),
        ("signed_in", Authority::SignedIn),
        ("none", Authority::None),
    ] {
        let mut m = publish_manifest();
        m["authority"] = json!(raw);
        m["streams"][0].as_object_mut().unwrap().remove("every");
        let taken = take_manifest(&m, false).expect(raw);
        assert!(taken.set_aside.is_empty(), "{raw}: {:?}", taken.set_aside);
        assert_eq!(taken.manifest.authority, Some(expected));
        assert!(check_plugin_manifest(&taken.manifest).is_ok());
    }
}

#[test]
fn manifest_authority_refuses_project_and_malformed_fail_closed() {
    // Project authority is meaningless outside a project and must refuse the whole file.
    let mut project_auth = publish_manifest();
    project_auth["authority"] = json!("project:fleet:read");
    project_auth["streams"][0].as_object_mut().unwrap().remove("every");
    let err = take_manifest(&project_auth, false).unwrap_err();
    assert!(
        err.faults.iter().any(|f| f.at == "authority"),
        "expected authority fault: {err:?}"
    );
    assert!(faults(project_auth).iter().any(|f| f.starts_with("authority:")));

    // Invalid dotted part refuses the whole file.
    let mut bad_part = publish_manifest();
    bad_part["authority"] = json!("software:Bad..Part:write");
    bad_part["streams"][0].as_object_mut().unwrap().remove("every");
    let err = take_manifest(&bad_part, false).unwrap_err();
    assert!(
        err.faults.iter().any(|f| f.at == "authority"),
        "expected authority fault: {err:?}"
    );

    // Unparseable authority must refuse the whole file, never silently drop to public.
    for bogus in [json!("developer"), json!("software:example:delete"), json!(42)] {
        let mut m = publish_manifest();
        m["authority"] = bogus.clone();
        m["streams"][0].as_object_mut().unwrap().remove("every");
        let err = take_manifest(&m, false).unwrap_err();
        assert!(
            err.faults.iter().any(|f| f.at == "authority"),
            "{bogus}: {err:?}"
        );
    }
}

#[test]
fn stream_every_accepts_bounded_deployment_prepare_with_software_write_authority() {
    assert_eq!(STREAM_EVERY_MIN, 30);
    assert_eq!(STREAM_EVERY_MAX, 3600);
    for seconds in [STREAM_EVERY_MIN, 55, STREAM_EVERY_MAX] {
        let mut m = publish_manifest();
        m["streams"][0]["every"] = json!(seconds);
        let taken = take_manifest(&m, false).expect("valid every");
        assert!(taken.set_aside.is_empty(), "{seconds}: {:?}", taken.set_aside);
        assert_eq!(taken.manifest.streams[0].every, Some(seconds));
        assert!(check_plugin_manifest(&taken.manifest).is_ok());
    }
}

#[test]
fn stream_every_refuses_out_of_bounds_or_wrong_scope_or_missing_authority() {
    // Below min / above max.
    for bad in [0u64, 29, 3601] {
        let mut m = publish_manifest();
        m["streams"][0]["every"] = json!(bad);
        assert!(
            faults(m).iter().any(|f| f.starts_with("streams[0].every:")),
            "expected every fault for {bad}"
        );
    }

    // Missing or non-software-write manifest authority.
    for auth in [None, Some("none"), Some("signed_in"), Some("software:example:read")] {
        let mut m = publish_manifest();
        match auth {
            Some(v) => m["authority"] = json!(v),
            None => {
                m.as_object_mut().unwrap().remove("authority");
            }
        }
        assert!(
            faults(m).iter().any(|f| f.starts_with("streams[0].every:")),
            "expected every fault for authority={auth:?}"
        );
    }

    // Missing prepare.
    let mut no_prepare = publish_manifest();
    no_prepare["streams"][0].as_object_mut().unwrap().remove("prepare");
    assert!(
        faults(no_prepare)
            .iter()
            .any(|f| f.starts_with("streams[0].every:"))
    );

    // Device stream.
    let mut device = publish_manifest();
    device["streams"][0]["device"] = json!(true);
    assert!(
        faults(device)
            .iter()
            .any(|f| f.starts_with("streams[0].every:"))
    );

    // Project stream (not deployment).
    let mut project = publish_manifest();
    project["streams"][0].as_object_mut().unwrap().remove("scope");
    project["commands"][0]["arguments"] = json!({
        "type": "object",
        "required": ["project"],
        "properties": { "project": { "type": "string", "description": "Project." } }
    });
    assert!(
        faults(project)
            .iter()
            .any(|f| f.starts_with("streams[0].every:"))
    );
}
