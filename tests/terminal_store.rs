use openxterm::controllers::terminal_store::{
    duplicated_bindings, orphaned_by_close, referenced_terminals, unreachable_terminals,
    TerminalId, TerminalIdAllocator,
};

fn ids(raw: &[u64]) -> Vec<TerminalId> {
    raw.iter().copied().map(TerminalId::from_raw).collect()
}

#[test]
fn ids_are_unique_and_never_reused() {
    let mut allocator = TerminalIdAllocator::new();
    let first = allocator.allocate();
    let second = allocator.allocate();
    let third = allocator.allocate();

    assert_ne!(first, second);
    assert_ne!(second, third);
    // Retiring a terminal must not hand its id to the next one: a pane still
    // holding the old id would otherwise start showing an unrelated terminal.
    let after_a_close = allocator.allocate();
    assert_ne!(after_a_close, first);
    assert_ne!(after_a_close, second);
    assert_ne!(after_a_close, third);
}

#[test]
fn an_id_survives_a_round_trip_through_its_raw_value() {
    let mut allocator = TerminalIdAllocator::new();
    let id = allocator.allocate();
    assert_eq!(TerminalId::from_raw(id.get()), id);
}

#[test]
fn restoring_resumes_above_every_id_already_in_use() {
    // A restored workspace brings its own ids. Allocation has to continue past
    // them, or a newly opened terminal collides with a restored one.
    let mut allocator = TerminalIdAllocator::new();
    allocator.resume_after(ids(&[4, 9, 2]));

    let next = allocator.allocate();
    assert_eq!(next.get(), 10);
    assert!(!ids(&[4, 9, 2]).contains(&next));
}

#[test]
fn resuming_never_moves_allocation_backwards() {
    let mut allocator = TerminalIdAllocator::new();
    let high = {
        for _ in 0..5 {
            allocator.allocate();
        }
        allocator.allocate()
    };
    allocator.resume_after(ids(&[0, 1]));

    assert!(allocator.allocate().get() > high.get());
}

#[test]
fn referenced_terminals_is_the_union_of_every_pane_list() {
    let a = ids(&[1, 2]);
    let b = ids(&[3]);
    let referenced = referenced_terminals([a.as_slice(), b.as_slice()]);

    assert_eq!(referenced.len(), 3);
    assert!(referenced.contains(&TerminalId::from_raw(2)));
    assert!(!referenced.contains(&TerminalId::from_raw(9)));
}

#[test]
fn closing_a_tab_orphans_only_what_nothing_else_shows() {
    let closing = ids(&[1, 2, 3]);
    let survivor = ids(&[2]);

    // 2 is still on screen in another tab, so closing must not kill it.
    assert_eq!(
        orphaned_by_close(&closing, [survivor.as_slice()]),
        ids(&[1, 3])
    );
}

#[test]
fn closing_the_last_tab_orphans_everything_it_held() {
    let closing = ids(&[7, 8]);
    let nothing: [&[TerminalId]; 0] = [];
    assert_eq!(orphaned_by_close(&closing, nothing), ids(&[7, 8]));
}

#[test]
fn orphans_are_reported_once_and_in_the_order_the_tab_held_them() {
    let closing = ids(&[5, 1, 5]);
    let nothing: [&[TerminalId]; 0] = [];
    assert_eq!(orphaned_by_close(&closing, nothing), ids(&[5, 1]));
}

#[test]
fn a_terminal_no_pane_points_at_is_unreachable() {
    let panes = ids(&[1]);
    assert_eq!(
        unreachable_terminals(ids(&[1, 2]), [panes.as_slice()]),
        ids(&[2])
    );
}

#[test]
fn every_terminal_is_reachable_while_a_pane_holds_it() {
    let a = ids(&[1]);
    let b = ids(&[2]);
    assert!(
        unreachable_terminals(ids(&[1, 2]), [a.as_slice(), b.as_slice()]).is_empty(),
        "a terminal bound to a pane must never read as unreachable"
    );
}

#[test]
fn a_terminal_bound_twice_is_reported() {
    // The model forbids this: a pty has one size, and two viewports would
    // renegotiate it from their own rects every frame.
    let a = ids(&[1, 2]);
    let b = ids(&[2]);
    assert_eq!(duplicated_bindings([a.as_slice(), b.as_slice()]), ids(&[2]));
}

#[test]
fn distinct_bindings_are_not_reported_as_duplicates() {
    let a = ids(&[1]);
    let b = ids(&[2]);
    assert!(duplicated_bindings([a.as_slice(), b.as_slice()]).is_empty());
}
