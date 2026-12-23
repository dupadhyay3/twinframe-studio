//! `libobs` has one global core per process, so this file holds one test.

use obs::{Obs, StartupError};

#[test]
fn starts_and_shuts_down() {
    assert_eq!(
        Obs::startup("en\0US").unwrap_err(),
        StartupError::InvalidLocale
    );

    let core = Obs::startup("en-US").expect("first start");
    let version = core.version();
    assert_eq!((version.major, version.minor), (33, 0), "pinned release");
    assert_eq!(
        Obs::startup("en-US").unwrap_err(),
        StartupError::Failed,
        "only one core can run"
    );
    drop(core);

    drop(Obs::startup("en-US").expect("restart after shutdown"));
}
