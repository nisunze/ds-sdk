//! A plugin file's `needs.core` against a core's own version: three numbers compared in order.

use ds_core_door::BUILT_FOR;
use ds_core_door_manifest::{core_fits, core_version};

#[test]
fn a_core_runs_a_file_that_needs_its_version_or_an_older_one() {
    assert!(core_fits("1.3.68", "1.3.68"));
    assert!(core_fits("1.3.68", "1.3.70"));
    assert!(core_fits("1.3.68", "1.4.0"));
    assert!(core_fits("1.3.68", "2.0.0"));
    // Numbers, not text: 1.3.100 is newer than 1.3.68.
    assert!(core_fits("1.3.68", "1.3.100"));
    assert!(core_fits("1.3.68", "v1.3.68"));
}

#[test]
fn a_core_older_than_the_need_holds_the_file_back() {
    assert!(!core_fits("1.3.68", "1.3.67"));
    assert!(!core_fits("1.3.100", "1.3.99"));
    assert!(!core_fits("2.0.0", "1.9.9"));
    // Control: what is not three numbers is no need and holds nothing back.
    assert!(core_fits("soon", "1.0.0"));
    assert!(core_fits("1.3.68", ""));
}

#[test]
fn this_core_runs_a_file_built_with_its_own_door_and_the_contract_never_goes_back() {
    let own = core_version().expect("a core always says its version");
    assert!(
        core_fits(BUILT_FOR, own),
        "this core ({own}) runs plugins stamped {BUILT_FOR}"
    );
    assert!(
        !core_fits(BUILT_FOR, "1.4.531"),
        "a core without governed arguments holds the file back"
    );
    assert!(
        !core_fits(BUILT_FOR, "1.4.532"),
        "a core that refuses a shortcut of two letters holds the file back"
    );
}
