use ds_core_door_manifest::{Manifest, SyncPriority, check_plugin_manifest, take_manifest};
use ds_fixture_model_plugin::{ARTIFACTS_STREAM, MODELS_STREAM, manifest};

#[test]
fn worked_model_plugin_manifest_passes_door_conformance_and_declares_channels() {
    let m: Manifest = manifest();
    assert_eq!(m.plugin, "workbench");
    let capabilities: Vec<_> = m.capabilities.iter().map(|capability| capability.id.as_str()).collect();
    assert_eq!(capabilities, ["model.lifecycle", "artifact.producer"]);
    assert_eq!(m.things.len(), 1);
    let thing = &m.things[0];
    assert_eq!(thing.kind, "workbench.specimen");
    assert!(thing.models);
    assert_eq!(thing.previews.len(), 2);
    assert_eq!(thing.artifact_slots.len(), 1);
    assert!(thing.artifact_slots[0].on_demand);

    // Model stream is eager (normal); derived artifact stream is low priority.
    let models_stream = m.streams.iter().find(|s| s.id == MODELS_STREAM).unwrap();
    assert_eq!(models_stream.priority, Some(SyncPriority::Normal));
    let artifacts_stream = m.streams.iter().find(|s| s.id == ARTIFACTS_STREAM).unwrap();
    assert_eq!(artifacts_stream.priority, Some(SyncPriority::Low));

    // Round-trip through `take_manifest` leaves zero set-aside entries.
    let raw = serde_json::to_value(&m).unwrap();
    let taken = take_manifest(&raw, false).expect("manifest taken cleanly");
    assert!(taken.set_aside.is_empty(), "{:?}", taken.set_aside);
    assert!(check_plugin_manifest(&taken.manifest).is_ok());
}
