//! Tests for `openxterm::controllers::settings_catalog`.

use std::collections::HashSet;

use openxterm::controllers::settings_catalog::{
    entries_for, entry, group_blurb, groups_for, location, search, SettingsPage, CATALOG, GROUPS,
    MAX_VISIBLE_RESULTS,
};

#[test]
fn every_page_has_a_label_and_a_summary_that_explains_it() {
    // The page list iterates ALL, so a variant missing from it is unreachable.
    assert_eq!(SettingsPage::ALL.len(), 6);
    let mut labels = HashSet::new();
    for page in SettingsPage::ALL {
        assert!(!page.label().is_empty(), "{page:?} label");
        // The summary is what makes a page self-describing instead of a bare
        // grid of rows, so it must actually say something.
        assert!(
            page.summary().len() > 20,
            "{page:?} summary is too thin to explain the page"
        );
        assert!(
            page.summary().ends_with('.'),
            "{page:?} summary reads as prose"
        );
        assert!(labels.insert(page.label()), "duplicate label on {page:?}");
    }
}

#[test]
fn settings_opens_on_general() {
    // Opening Settings should land somewhere neutral rather than on whichever
    // page happened to be last in the enum.
    assert_eq!(SettingsPage::default(), SettingsPage::General);
    assert_eq!(SettingsPage::General.order(), 0);
    // Order follows the page list, which is what search results are sorted by.
    assert!(SettingsPage::General.order() < SettingsPage::Snippets.order());
}

#[test]
fn the_clipboard_settings_have_their_own_page() {
    // The reason for the original rework: these controls were unfindable midway
    // down a twelve-row Terminal list, so they get a page whose summary names
    // both halves of what it covers.
    let clipboard = SettingsPage::Clipboard;
    assert_eq!(clipboard.label(), "Clipboard");
    let summary = clipboard.summary().to_lowercase();
    assert!(summary.contains("copy") && summary.contains("paste"));
}

#[test]
fn the_two_tables_agree_with_each_other() {
    // Held together by this test rather than by care: an entry filed under a
    // group that does not exist would draw in no group at all, and a group with
    // no entries is a heading the search can never lead anyone to.
    for entry in CATALOG {
        assert!(
            group_blurb(entry.page, entry.group).is_some(),
            "{}: group {:?} is not in GROUPS for {:?}",
            entry.label,
            entry.group,
            entry.page
        );
    }
    for group in GROUPS {
        assert!(
            entries_for(group.page).any(|entry| entry.group == group.title),
            "{:?} \u{203a} {} has no settings under it",
            group.page,
            group.title
        );
    }
}

#[test]
fn every_page_and_group_is_described() {
    for page in SettingsPage::ALL {
        let groups: Vec<&str> = groups_for(page).map(|group| group.title).collect();
        assert!(!groups.is_empty(), "{page:?} has no groups");
        let mut seen = HashSet::new();
        for group in groups_for(page) {
            assert!(
                seen.insert(group.title),
                "{page:?} lists {} twice",
                group.title
            );
            assert!(
                group.blurb.len() > 20,
                "{page:?} \u{203a} {}: blurb is too thin to introduce the group",
                group.title
            );
        }
        assert!(
            entries_for(page).count() > 0,
            "{page:?} has no searchable settings"
        );
    }
}

#[test]
fn every_setting_is_described_and_placed() {
    let mut seen = HashSet::new();
    for entry in CATALOG {
        assert!(!entry.label.is_empty());
        assert!(
            entry.blurb.len() > 20,
            "{}: blurb is too thin to say what it does",
            entry.label
        );
        assert!(
            entry.blurb.ends_with('.'),
            "{}: blurb reads as prose",
            entry.label
        );
        assert!(
            !entry.keywords.is_empty(),
            "{}: no keywords, so only its own label finds it",
            entry.label
        );
        for keyword in entry.keywords {
            assert_eq!(
                *keyword,
                keyword.to_lowercase(),
                "{}: keywords are matched lowercased",
                entry.label
            );
        }
        // A page may repeat a label under different groups, but not within one.
        assert!(
            seen.insert((entry.page, entry.group, entry.label)),
            "{:?} \u{203a} {} lists {} twice",
            entry.page,
            entry.group,
            entry.label
        );
    }
}

#[test]
fn an_empty_query_finds_nothing_rather_than_everything() {
    // Results take the page's place, so an empty box must leave the page there.
    assert!(search("").is_empty());
    assert!(search("   ").is_empty());
}

#[test]
fn a_setting_is_found_by_its_own_name_first() {
    let hits = search("bell");
    assert_eq!(hits[0].label, "Bell");
    assert_eq!(hits[0].page, SettingsPage::Terminal);
    // Not just first: the other settings whose descriptions mention it must
    // rank below, not above.
    assert!(hits.iter().skip(1).all(|hit| hit.label != "Bell"));
}

#[test]
fn the_search_finds_a_setting_by_what_people_call_it() {
    // The whole point: "right-click paste" is not in any label. It was the
    // example that motivated the page split, and a page split alone did not
    // fix it - you still had to guess which page.
    let hits = search("right-click");
    assert!(!hits.is_empty(), "nothing matched right-click");
    assert_eq!(hits[0].label, "Mouse paste");
    assert_eq!(hits[0].page, SettingsPage::Clipboard);

    // A gesture finds the setting that governs it.
    let sidebar = search("ctrl+shift+b");
    assert!(!sidebar.is_empty());
    assert_eq!(sidebar[0].label, "Show the contextual sidebar");

    // And a synonym nobody put in a label.
    assert!(search("osc52")
        .iter()
        .any(|hit| hit.label == "Remote clipboard"));
    assert!(search("prefs.json")
        .iter()
        .any(|hit| hit.label == "Preferences file"));
    assert!(search("xresources")
        .iter()
        .any(|hit| hit.label.contains("Import")));
}

#[test]
fn a_second_word_narrows_the_search() {
    let paste = search("paste");
    let mouse_paste = search("paste mouse");
    assert!(
        mouse_paste.len() < paste.len(),
        "{} results for two terms, {} for one",
        mouse_paste.len(),
        paste.len()
    );
    assert_eq!(mouse_paste[0].label, "Mouse paste");
    // Everything left still answers both words - `Selection` survives because
    // it is a mouse gesture in the Copy and paste group, which is a fair hit.
    for hit in &mouse_paste {
        assert_eq!(hit.page, SettingsPage::Clipboard, "{}", hit.label);
    }
}

#[test]
fn a_query_nothing_answers_returns_nothing() {
    assert!(search("kubernetes").is_empty());
    // One term hitting is not enough when the other does not.
    assert!(search("bell kubernetes").is_empty());
}

#[test]
fn search_results_are_stable_between_equal_scores() {
    // The list is drawn under the box as it is typed, so an order that depends
    // on the catalog's internal iteration would visibly shuffle.
    let first = search("lock");
    let again = search("LOCK");
    let labels: Vec<&str> = first.iter().map(|hit| hit.label).collect();
    let again_labels: Vec<&str> = again.iter().map(|hit| hit.label).collect();
    assert_eq!(labels, again_labels);
    assert!(labels.len() >= 3, "{labels:?}");
}

#[test]
fn a_result_says_where_it_lives() {
    let hits = search("retention");
    assert_eq!(
        location(hits[0]),
        "Logging \u{203a} Session history on disk"
    );
    // Enough to answer a vague query, and few enough to read.
    const { assert!(MAX_VISIBLE_RESULTS >= 4 && MAX_VISIBLE_RESULTS <= 10) };
}

#[test]
fn every_setting_is_reachable_by_typing_its_label() {
    // A setting no query can find is worse than one with no keywords, because
    // the search box promises it is there.
    for entry in CATALOG {
        let hits = search(entry.label);
        // Compared by value, not by address: a `const` holding a reference is
        // inlined at each use, so two crates reading `CATALOG` need not see one
        // promoted static.
        assert!(
            hits.iter().any(|hit| **hit == *entry),
            "{:?} \u{203a} {} cannot be found by its own label",
            entry.page,
            entry.label
        );
    }
}

#[test]
fn paste_safety_is_found_by_searching_for_multiline() {
    let hits = search("multiline");

    assert!(hits.iter().any(|entry| entry.label == "Paste safety"));
}

#[test]
fn a_setting_is_looked_up_by_page_and_label() {
    // The pages draw each row's title and sentence from here, so a label is
    // unique on its page and not only within its group.
    for listed in CATALOG {
        assert_eq!(
            entry(listed.page, listed.label),
            Some(listed),
            "{:?} \u{203a} {}",
            listed.page,
            listed.label
        );
    }
    assert_eq!(entry(SettingsPage::General, "Bell"), None);
    assert_eq!(entry(SettingsPage::Terminal, "bell"), None);
}

#[test]
fn settings_that_were_missing_from_the_search_are_in_it() {
    for (query, label) in [
        ("persistent", "Persistent local shells"),
        ("motion", "Reduce motion"),
        ("wayland", "Use native Wayland"),
    ] {
        assert_eq!(search(query)[0].label, label, "{query}");
    }
}
