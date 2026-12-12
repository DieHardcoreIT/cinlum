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
    // Use the original release's stored digest for 1234, independent of today's writer.
    let db = rusqlite::Connection::open(data.path().join("plezy.sqlite3")).unwrap();
    let original = "332cb3d4b9a4de33202e4c551ff4c13a9b806f6446156c1ba24dd55895f467e9";
    db.execute(
        "UPDATE profiles SET pin_hash = ?1 WHERE id = ?2",
        rusqlite::params![original, profile.id],
    )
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
    let saved: String = db
        .query_row(
            "SELECT pin_hash FROM profiles WHERE id = ?1",
            [&profile.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(saved, original);
    assert!(!data.path().join("cinlum.sqlite3").exists());
}

#[test]
fn initialized_cinlum_data_wins_without_overwriting_legacy_data() {
    let data = tempdir().unwrap();
    let current = data.path().join("Cinlum");
    let legacy = data.path().join("Plezy");
    let resolve = || {
        std::path::PathBuf::from(storage::resolve_apple_data_directory(
            data.path().to_string_lossy().into_owned(),
        ))
    };
    assert_eq!(resolve(), current);
    let _old_store = Storage::open(legacy.join("plezy.sqlite3")).unwrap();
    assert_eq!(resolve(), legacy);
    let _new_store = Storage::open(current.join("cinlum.sqlite3")).unwrap();
    assert_eq!(resolve(), current);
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

#[test]
fn new_profiles_use_versioned_cinlum_pins_across_restarts() {
    let data = tempdir().unwrap();
    let path = storage::database_path(data.path());
    let profile = Storage::open(&path)
        .unwrap()
        .create_profile("New".into(), None, None, Some("1234".into()))
        .unwrap();
    let saved: String = rusqlite::Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT pin_hash FROM profiles WHERE id = ?1",
            [&profile.id],
            |row| row.get(0),
        )
        .unwrap();
    assert!(saved.starts_with("cinlum-v1:"));
    let reopened = Storage::open(&path).unwrap();
    assert!(reopened.switch_profile(&profile.id, None).is_err());
    assert!(reopened.switch_profile(&profile.id, Some("0000")).is_err());
    assert!(reopened.switch_profile(&profile.id, Some("1234")).is_ok());
}
