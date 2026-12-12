use cinlum_core::{
    CinlumEngine,
    services::deep_links,
    storage::{self, Storage},
};
use tempfile::tempdir;

#[test]
fn new_installation_uses_cinlum_database_and_own_link_scheme() {
    let data = tempdir().unwrap();
    let _engine = CinlumEngine::new(data.path().to_string_lossy().into()).unwrap();
    assert!(data.path().join("cinlum.sqlite3").is_file());
    assert!(!data.path().join("plezy.sqlite3").exists());
    assert!(deep_links::parse_deep_link("cinlum://open?profile=Default").is_ok());
    assert!(deep_links::parse_deep_link("plezy://open?profile=Default").is_err());
}

#[test]
fn legacy_database_preserves_profiles_pins_and_live_wal() {
    let data = tempdir().unwrap();
    // Keep this connection open so the new app must also read uncheckpointed WAL.
    let legacy = Storage::open(data.path().join("plezy.sqlite3")).unwrap();
    let profile = legacy
        .create_profile("Saved profile".into(), None, None, Some("1234".into()))
        .unwrap();
    let engine = CinlumEngine::new(data.path().to_string_lossy().into()).unwrap();
    assert!(
        engine
            .list_profiles()
            .unwrap()
            .iter()
            .any(|saved| saved.id == profile.id)
    );
    assert!(
        engine
            .switch_profile(profile.id.clone(), Some("0000".into()))
            .is_err()
    );
    assert_eq!(
        engine
            .switch_profile(profile.id.clone(), Some("1234".into()))
            .unwrap()
            .id,
        profile.id
    );
    assert!(!data.path().join("cinlum.sqlite3").exists());
}

#[test]
fn initialized_cinlum_data_wins_without_overwriting_legacy_data() {
    let data = tempdir().unwrap();
    let current = data.path().join("Cinlum");
    let legacy = data.path().join("Plezy");
    let _old_store = Storage::open(legacy.join("plezy.sqlite3")).unwrap();
    assert_eq!(
        storage::compatible_data_directory(current.clone(), legacy.clone()),
        legacy
    );
    let _new_store = Storage::open(current.join("cinlum.sqlite3")).unwrap();
    assert_eq!(
        storage::compatible_data_directory(current.clone(), legacy.clone()),
        current
    );
    assert!(legacy.join("plezy.sqlite3").is_file());
}

#[test]
fn new_database_takes_precedence_inside_a_legacy_directory() {
    let data = tempdir().unwrap();
    let _legacy = Storage::open(data.path().join("plezy.sqlite3")).unwrap();
    let _current = Storage::open(data.path().join("cinlum.sqlite3")).unwrap();
    assert_eq!(
        storage::database_path(data.path()),
        data.path().join("cinlum.sqlite3")
    );
}
