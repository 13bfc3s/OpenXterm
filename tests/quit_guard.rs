use openxterm::controllers::quit_guard::{quit_prompt, QuitActivity};

#[test]
fn an_idle_window_quits_without_asking() {
    assert_eq!(quit_prompt(QuitActivity::default(), true), None);
}

#[test]
fn turning_the_question_off_quits_at_once_even_when_connected() {
    let busy = QuitActivity {
        connections: 3,
        tunnels: 1,
        transfers: 2,
        unsaved_edits: 1,
    };
    assert_eq!(quit_prompt(busy, false), None);
}

#[test]
fn a_live_session_asks_and_says_it_will_disconnect() {
    let prompt = quit_prompt(
        QuitActivity {
            connections: 1,
            ..QuitActivity::default()
        },
        true,
    )
    .expect("a connected window asks");
    assert_eq!(prompt.headline, "Quit OpenXterm and disconnect?");
    assert_eq!(
        prompt.consequences,
        ["1 remote session will be disconnected"]
    );
}

#[test]
fn every_kind_of_activity_is_named_with_transfers_first() {
    let prompt = quit_prompt(
        QuitActivity {
            connections: 2,
            tunnels: 3,
            transfers: 1,
            unsaved_edits: 0,
        },
        true,
    )
    .unwrap();
    assert_eq!(
        prompt.consequences,
        [
            "1 file transfer will be cancelled",
            "2 remote sessions will be disconnected",
            "3 port-forwarding tunnels will close",
        ]
    );
}

#[test]
fn tunnels_alone_ask_without_mentioning_a_disconnect() {
    let prompt = quit_prompt(
        QuitActivity {
            tunnels: 1,
            ..QuitActivity::default()
        },
        true,
    )
    .unwrap();
    assert_eq!(prompt.headline, "Quit OpenXterm?");
    assert_eq!(prompt.consequences, ["1 port-forwarding tunnel will close"]);
}

#[test]
fn an_edit_not_uploaded_asks_first_and_comes_first() {
    // Quitting removes the local copies, so these are lost outright: the
    // worst thing on the list.
    let prompt = quit_prompt(
        QuitActivity {
            connections: 1,
            unsaved_edits: 2,
            ..QuitActivity::default()
        },
        true,
    )
    .unwrap();
    assert_eq!(
        prompt.consequences[0],
        "2 edited remote files are not uploaded; the changes will be lost"
    );
    let alone = quit_prompt(
        QuitActivity {
            unsaved_edits: 1,
            ..QuitActivity::default()
        },
        true,
    )
    .unwrap();
    assert_eq!(
        alone.consequences,
        ["1 edited remote file is not uploaded; the changes will be lost"]
    );
}
