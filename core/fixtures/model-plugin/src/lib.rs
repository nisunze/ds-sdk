//! Minimal worked model plugin built strictly on `ds-core-door`.
//!
//! Demonstrates the public plugin contract without importing core runtime internals,
//! cloud SDKs, or any vertical/domain logic:
//! - stable `model_id` distinct from human `display_name`
//! - expected-head + lease validation on save
//! - direct immutable revision opening by exact `(project, model_id, revision_id)`
//! - predictable revision-bound artifact slot replacement & late-result fencing
//! - dual declared previews selectable through Explorer

#![forbid(unsafe_code)]

use ds_core_door::{Answer, CommitOp, Refusal, Reply, Value};
use ds_core_door_manifest::{BoxFuture, Call, Manifest, Part, check_plugin_manifest};
use serde_json::json;

pub const MODELS_STREAM: &str = "workbench.models";
pub const REVISIONS_STREAM: &str = "workbench.revisions";
pub const ARTIFACTS_STREAM: &str = "workbench.artifacts";
pub const STALE_ARTIFACT_CODE: &str = "artifact_source_stale";

/// Parse and validate this plugin's manifest against `ds-core-door`.
pub fn manifest() -> Manifest {
    let manifest: Manifest =
        serde_json::from_str(include_str!("../manifest.json")).expect("valid fixture manifest");
    check_plugin_manifest(&manifest).expect("fixture manifest passes door checks");
    manifest
}

/// Stateless worked model plugin handler.
#[derive(Default)]
pub struct WorkbenchPart;

impl Part for WorkbenchPart {
    fn call<'a>(&'a self, call: Call<'a>) -> BoxFuture<'a, Answer> {
        Box::pin(async move { handle(&call) })
    }
}

fn doc<'a>(call: &'a Call<'a>, stream: &str, key: &str) -> Option<&'a Value> {
    call.documents
        .get(stream)?
        .get(key)?
        .as_ref()
        .map(|d| &d.value)
}

fn doc_sha<'a>(call: &'a Call<'a>, stream: &str, key: &str) -> Option<&'a str> {
    call.documents
        .get(stream)?
        .get(key)?
        .as_ref()
        .map(|d| d.sha256.as_str())
}

fn handle(call: &Call<'_>) -> Answer {
    match call.command {
        "workbench.list" => {
            let mut rows = Vec::new();
            if let Some(models) = call.documents.get(MODELS_STREAM) {
                for (model_id, entry) in models {
                    let Some(entry) = entry else { continue };
                    let head = &entry.value;
                    let display_name = head["name"].as_str().unwrap_or(model_id);
                    rows.push(json!({
                        "id": model_id,
                        "name": display_name,
                        "facts": {
                            "model_id": model_id,
                            "revision": head["revision"].as_str().unwrap_or(""),
                            "state": head["state"].as_str().unwrap_or("active"),
                        }
                    }));
                }
            }
            Ok(Reply::data(json!({ "things": rows })))
        }
        "workbench.facts" => {
            let model_id = call.args["model_id"].as_str().unwrap_or_default();
            let Some(head) = doc(call, MODELS_STREAM, model_id) else {
                return Err(Refusal::new(
                    "model_not_found",
                    format!("No specimen with model_id {model_id}."),
                ));
            };
            Ok(Reply::data(json!({
                "model_id": model_id,
                "display_name": head["name"],
                "head_revision_id": head["revision"],
                "version": head["version"],
                "lock": head["lock"],
            })))
        }
        "workbench.preview_summary" => {
            let model_id = call.args["model_id"].as_str().unwrap_or_default();
            let Some(head) = doc(call, MODELS_STREAM, model_id) else {
                return Err(Refusal::new(
                    "model_not_found",
                    format!("No specimen with model_id {model_id}."),
                ));
            };
            Ok(Reply::data(json!({
                "renderer": "workbench:summary",
                "model_id": model_id,
                "display_name": head["name"],
                "revision": head["revision"],
            })))
        }
        "workbench.preview_schematic" => {
            let model_id = call.args["model_id"].as_str().unwrap_or_default();
            let Some(head) = doc(call, MODELS_STREAM, model_id) else {
                return Err(Refusal::new(
                    "model_not_found",
                    format!("No specimen with model_id {model_id}."),
                ));
            };
            Ok(Reply::data(json!({
                "renderer": "workbench:schematic",
                "model_id": model_id,
                "nodes": head["payload"]["nodes"].clone(),
            })))
        }
        "workbench.save" => {
            let model_id = call.args["model_id"].as_str().unwrap_or_default();
            let revision_id = call.args["revision_id"].as_str().unwrap_or_default();
            let expected = call.args.get("expected_head_revision_id").and_then(Value::as_str);
            let existing = doc(call, MODELS_STREAM, model_id);
            let existing_sha = doc_sha(call, MODELS_STREAM, model_id);
            let caller = call.person.as_ref().map(|p| p.subject.as_str()).unwrap_or("local");

            let mut parent_rev: Option<String> = None;
            let mut version = 1u64;
            if let Some(head) = existing {
                let current_rev = head["revision"].as_str().unwrap_or_default();
                parent_rev = Some(current_rev.to_owned());
                version = head["version"].as_u64().unwrap_or(1);
                if let Some(holder) = head["lock"]["by"].as_str().filter(|h| !h.is_empty())
                    && holder != caller
                {
                    let expires = head["lock"]["expires_at_sec"].as_u64().unwrap_or(u64::MAX);
                    if expires > call.now {
                        return Err(Refusal::new(
                            "lease_held_by_other",
                            format!("Specimen {model_id} is leased by {holder}."),
                        ));
                    }
                }
                if let Some(expected_rev) = expected
                    && expected_rev != current_rev
                {
                    return Err(Refusal::new(
                        "expected_head_mismatch",
                        format!("Expected head {expected_rev}, found {current_rev}."),
                    ));
                }
            } else if let Some(expected_rev) = expected
                && !expected_rev.is_empty()
            {
                return Err(Refusal::new(
                    "expected_head_mismatch",
                    format!("Expected head {expected_rev}, but model does not exist yet."),
                ));
            }

            let display_name = call
                .args
                .get("display_name")
                .and_then(Value::as_str)
                .or_else(|| existing.and_then(|h| h["name"].as_str()))
                .unwrap_or(model_id);
            let payload = call.args["payload"].clone();
            let head_value = json!({
                "id": model_id,
                "kind": "workbench.specimen",
                "name": display_name,
                "version": version,
                "revision": revision_id,
                "state": "active",
                "lock": Value::Null,
                "payload": payload,
            });
            let rev_key = format!("{model_id}/{revision_id}");
            let rev_value = json!({
                "scope_id": call.args["project"],
                "model_id": model_id,
                "revision_id": revision_id,
                "parent_revision_id": parent_rev,
                "version": version,
                "payload": payload,
                "created_by": caller,
            });

            let mut reply = Reply::data(json!({
                "model_id": model_id,
                "display_name": display_name,
                "revision_id": revision_id,
                "parent_revision_id": parent_rev,
            }));
            reply.commit.push(CommitOp::put(MODELS_STREAM, model_id.to_owned(), head_value)
                .over(existing_sha.map(|s| json!(s))));
            reply.commit.push(CommitOp::put(REVISIONS_STREAM, rev_key, rev_value).over(Value::Null));
            Ok(reply)
        }
        "workbench.open_revision" => {
            let model_id = call.args["model_id"].as_str().unwrap_or_default();
            let requested_rev = call
                .args
                .get("revision_id")
                .and_then(Value::as_str)
                .filter(|r| !r.is_empty());
            let target_rev = match requested_rev {
                Some(rev) => rev.to_owned(),
                None => {
                    let Some(head) = doc(call, MODELS_STREAM, model_id) else {
                        return Err(Refusal::new(
                            "model_not_found",
                            format!("No specimen with model_id {model_id}."),
                        ));
                    };
                    head["revision"].as_str().unwrap_or_default().to_owned()
                }
            };
            let rev_key = format!("{model_id}/{target_rev}");
            let Some(rev) = doc(call, REVISIONS_STREAM, &rev_key) else {
                return Err(Refusal::new(
                    "model_not_found",
                    format!("No revision {target_rev} for model {model_id}."),
                ));
            };
            Ok(Reply::data(json!({
                "model_id": model_id,
                "revision_id": target_rev,
                "immutable": true,
                "payload": rev["payload"],
            })))
        }
        "workbench.artifact_publish" => {
            let model_id = call.args["model_id"].as_str().unwrap_or_default();
            let slot = call.args["slot"].as_str().unwrap_or_default();
            let source_rev = call.args["source_revision_id"].as_str().unwrap_or_default();
            let Some(head) = doc(call, MODELS_STREAM, model_id) else {
                return Err(Refusal::new(
                    "model_not_found",
                    format!("No specimen with model_id {model_id}."),
                ));
            };
            let current_rev = head["revision"].as_str().unwrap_or_default();
            if source_rev != current_rev {
                let mut refused = Refusal::new(
                    STALE_ARTIFACT_CODE,
                    format!(
                        "Artifact for {model_id}/{slot} was computed from {source_rev}, but current head is {current_rev}."
                    ),
                );
                refused.detail = Some(json!({
                    "model_id": model_id,
                    "slot": slot,
                    "source_revision_id": source_rev,
                    "current_head_revision_id": current_rev,
                }));
                return Err(refused);
            }
            let slot_key = format!("{model_id}/{slot}");
            let existing = doc(call, ARTIFACTS_STREAM, &slot_key);
            let existing_sha = doc_sha(call, ARTIFACTS_STREAM, &slot_key);
            let edition = existing
                .and_then(|e| e["edition"].as_u64())
                .map_or(1, |prev| prev + 1);
            let replaced = existing.is_some();
            let record = json!({
                "model_id": model_id,
                "slot": slot,
                "source_revision_id": source_rev,
                "edition": edition,
                "transfer_channel": "artifacts",
                "summary": call.args["summary"],
            });
            let mut reply = Reply::data(json!({
                "slot_key": slot_key,
                "model_id": model_id,
                "slot": slot,
                "source_revision_id": source_rev,
                "edition": edition,
                "replaced": replaced,
            }));
            reply.commit.push(CommitOp::put(ARTIFACTS_STREAM, slot_key, record)
                .over(existing_sha.map(|s| json!(s))));
            Ok(reply)
        }
        other => Err(Refusal::new("command_unknown", format!("Unknown command {other}"))),
    }
}
