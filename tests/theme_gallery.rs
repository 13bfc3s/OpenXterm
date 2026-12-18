//! Tests for `openxterm::controllers::theme_gallery`.

use openxterm::controllers::theme_gallery::{filter, result_summary, sections, ThemeCard, Tone};

fn card(label: &str, section: &str, author: Option<&str>, dark: bool) -> ThemeCard {
    ThemeCard {
        key: label.to_string(),
        label: label.to_string(),
        author: author.map(str::to_owned),
        section: section.to_string(),
        dark,
        swatches: vec![[0, 0, 0], [255, 255, 255]],
        custom: false,
    }
}

fn sample() -> Vec<ThemeCard> {
    vec![
        card("System default", "Stock", None, true),
        card("Light", "Stock", None, false),
        card("OpenXterm Dark", "OpenXterm", None, true),
        card("Solarized Dark", "Ported", None, true),
        card("Solarized Light", "Ported", None, false),
        card(
            "Mostly Bright",
            "terminal.sexy collection",
            Some("m83"),
            false,
        ),
        card(
            "Gotham",
            "terminal.sexy collection",
            Some("whatyouhide"),
            true,
        ),
    ]
}

#[test]
fn an_unfiltered_gallery_shows_everything_in_catalog_order() {
    let cards = sample();
    let shown = filter(&cards, "", Tone::Any);
    assert_eq!(shown.len(), cards.len());
    let labels: Vec<&str> = shown.iter().map(|card| card.label.as_str()).collect();
    assert_eq!(labels[0], "System default");
    assert_eq!(labels[labels.len() - 1], "Gotham");
}

#[test]
fn the_tone_filter_answers_the_question_a_name_cannot() {
    // "I want a light one" is the most common way to narrow thirty-odd schemes
    // and the one thing a name never tells you: `Mostly Bright` and `Dawn`
    // sound alike and only one of them is light.
    let cards = sample();
    let light = filter(&cards, "", Tone::Light);
    let labels: Vec<&str> = light.iter().map(|card| card.label.as_str()).collect();
    assert_eq!(labels, ["Light", "Solarized Light", "Mostly Bright"]);
    let dark = filter(&cards, "", Tone::Dark);
    assert_eq!(dark.len(), cards.len() - light.len());
    for tone in Tone::ALL {
        assert!(!tone.label().is_empty(), "{tone:?} label");
    }
}

#[test]
fn every_term_has_to_hit_so_a_second_word_narrows() {
    let cards = sample();
    assert_eq!(filter(&cards, "solarized", Tone::Any).len(), 2);
    let narrowed = filter(&cards, "solarized light", Tone::Any);
    assert_eq!(narrowed.len(), 1);
    assert_eq!(narrowed[0].label, "Solarized Light");
    // If terms were OR-ed this would also match every other light scheme.
    assert!(!narrowed.iter().any(|card| card.label == "Mostly Bright"));
}

#[test]
fn the_query_reaches_the_author_and_the_section() {
    let cards = sample();
    // Someone who knows the collection looks for the author, not the name.
    let by_author = filter(&cards, "whatyouhide", Tone::Any);
    assert_eq!(by_author.len(), 1);
    assert_eq!(by_author[0].label, "Gotham");
    // And typing a family name is a reasonable way to ask for a whole section.
    assert_eq!(filter(&cards, "ported", Tone::Any).len(), 2);
    assert_eq!(filter(&cards, "terminal.sexy", Tone::Any).len(), 2);
}

#[test]
fn matching_ignores_case_and_surrounding_space() {
    let cards = sample();
    assert_eq!(filter(&cards, "  GOTHAM  ", Tone::Any).len(), 1);
    // Trimming to empty is the unfiltered case, not a query for the empty
    // string - which would match everything anyway, but by accident.
    assert_eq!(filter(&cards, "   ", Tone::Any).len(), cards.len());
}

#[test]
fn the_two_filters_compose() {
    let cards = sample();
    assert_eq!(filter(&cards, "solarized", Tone::Light).len(), 1);
    assert!(filter(&cards, "gotham", Tone::Light).is_empty());
}

#[test]
fn sections_keep_the_catalogs_order_not_the_alphabet() {
    let cards = sample();
    let shown = filter(&cards, "", Tone::Any);
    let grouped = sections(&shown);
    let headings: Vec<&str> = grouped.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        headings,
        ["Stock", "OpenXterm", "Ported", "terminal.sexy collection"]
    );
    assert_eq!(grouped[0].1.len(), 2);
    // Nothing is lost or duplicated in the grouping.
    let total: usize = grouped.iter().map(|(_, bucket)| bucket.len()).sum();
    assert_eq!(total, shown.len());
}

#[test]
fn an_emptied_section_disappears_rather_than_reordering_the_rest() {
    let cards = sample();
    let grouped = sections(&filter(&cards, "", Tone::Light));
    let headings: Vec<&str> = grouped.iter().map(|(name, _)| name.as_str()).collect();
    // "OpenXterm" held only a dark scheme, so it is gone - and the surviving
    // sections are still in their catalog order.
    assert_eq!(headings, ["Stock", "Ported", "terminal.sexy collection"]);
}

#[test]
fn a_section_split_by_another_keeps_its_first_position() {
    // Defensive: the catalogs are grouped, but a custom scheme appended to the
    // end of a list must not make its section appear twice.
    let cards = vec![
        card("A", "First", None, true),
        card("B", "Second", None, true),
        card("C", "First", None, true),
    ];
    let grouped = sections(&filter(&cards, "", Tone::Any));
    assert_eq!(grouped.len(), 2);
    assert_eq!(grouped[0].0, "First");
    assert_eq!(grouped[0].1.len(), 2);
}

#[test]
fn the_summary_says_what_the_filter_did() {
    // Unfiltered: just the count, no editorial.
    assert_eq!(
        result_summary(33, 33, "", Tone::Any, "scheme"),
        "33 schemes"
    );
    assert_eq!(result_summary(1, 1, "", Tone::Any, "scheme"), "1 scheme");

    let matched = result_summary(33, 6, "sol", Tone::Any, "scheme");
    assert!(matched.starts_with("6 of 33 schemes"), "{matched}");
    assert!(matched.contains("sol"), "{matched}");

    let toned = result_summary(33, 12, "", Tone::Light, "scheme");
    assert!(toned.contains("light only"), "{toned}");

    let both = result_summary(33, 2, "sol", Tone::Light, "scheme");
    assert!(
        both.contains("sol") && both.contains("light only"),
        "{both}"
    );

    // A gallery showing nothing is indistinguishable from one that failed, so
    // the empty case names the filter and says how to clear it.
    let empty = result_summary(33, 0, "zzz", Tone::Any, "scheme");
    assert!(empty.contains("zzz"), "{empty}");
    assert!(empty.contains("33"), "{empty}");
    assert!(empty.to_lowercase().contains("clear"), "{empty}");
}
