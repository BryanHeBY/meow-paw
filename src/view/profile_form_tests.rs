use super::subscription_name_valid;
use super::{Message, subscription_form_status};

#[test]
fn subscription_name_accepts_blank_and_counts_unicode_characters() {
    assert!(subscription_name_valid(""));
    assert!(subscription_name_valid("   "));
    assert!(subscription_name_valid(&"a".repeat(80)));
    assert!(!subscription_name_valid(&"a".repeat(81)));
    // The limit is in characters rather than UTF-8 bytes.
    assert!(subscription_name_valid(&"猫".repeat(80)));
    assert!(!subscription_name_valid(&"猫".repeat(81)));
}

#[test]
fn form_status_shows_pending_then_error_and_clears_on_retry() {
    let pending = Message::SavingSubscriptionName;
    let failure = Message::SubscriptionNameSaveFailed;
    assert_eq!(subscription_form_status(false, pending, None), None);
    assert_eq!(subscription_form_status(true, pending, None), Some(pending));
    assert_eq!(
        subscription_form_status(false, pending, Some(failure)),
        Some(failure)
    );
    assert_eq!(subscription_form_status(true, pending, None), Some(pending));
    assert_eq!(subscription_form_status(false, pending, None), None);
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn subscription_mutation_requires_an_idle_or_known_running_session() {
    use meow_paw::app::{EngineStatus, Snapshot};
    let mut snapshot = Snapshot::default();
    assert!(super::subscription_mutation_has_stable_session(&snapshot));
    snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
    assert!(!super::subscription_mutation_has_stable_session(&snapshot));
    snapshot.profile = Some("active.json".into());
    assert!(super::subscription_mutation_has_stable_session(&snapshot));
    snapshot.applying_profile = Some("candidate.json".into());
    assert!(!super::subscription_mutation_has_stable_session(&snapshot));
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn first_import_success_is_not_reported_for_a_different_profile() {
    use meow_paw::app::{EngineStatus, Snapshot};
    let path = std::path::Path::new("import.json");
    let mut snapshot = Snapshot::default();
    snapshot.engine = EngineStatus::Starting;
    assert_eq!(super::first_import_start_result(path, &snapshot), None);
    snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
    snapshot.profile = Some("other.json".into());
    assert_eq!(
        super::first_import_start_result(path, &snapshot),
        Some(Message::SubscriptionImportNotRunning)
    );
    snapshot.profile = Some(path.into());
    assert_eq!(
        super::first_import_start_result(path, &snapshot),
        Some(Message::SubscriptionImportRunning)
    );
}
