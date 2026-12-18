use openxterm::controllers::ssh_launch::{HostKeyCheckController, HostKeyCheckId};

#[test]
fn stale_host_key_results_cannot_replace_a_newer_check() {
    let mut checks = HostKeyCheckController::<String>::default();
    let first = checks.begin("prod");
    let second = checks.begin("prod");

    assert_ne!(first, second);
    assert!(!checks.complete(first, Ok("stale".to_string())));
    assert!(checks.is_pending("prod"));
    assert!(checks.complete(second, Ok("current".to_string())));
    assert_eq!(
        checks
            .result("prod")
            .map(|result| result.map(String::as_str)),
        Some(Ok("current"))
    );
}

#[test]
fn check_ids_bind_results_to_their_session() {
    let mut checks = HostKeyCheckController::<String>::default();
    let id = checks.begin("prod");
    let wrong = HostKeyCheckId::new("other", id.generation());

    assert!(!checks.complete(wrong, Ok("wrong".to_string())));
    assert!(checks.is_pending("prod"));
}

#[test]
fn invalidating_a_mutated_session_rejects_its_in_flight_result() {
    let mut checks = HostKeyCheckController::<String>::default();
    let id = checks.begin("prod");

    assert!(checks.invalidate("prod"));
    assert!(!checks.complete(id, Ok("old endpoint".to_string())));
    assert!(checks.result("prod").is_none());
}
