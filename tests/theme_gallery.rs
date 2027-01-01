//! Tests for `openxterm::controllers::theme_gallery`.

use openxterm::controllers::theme_gallery::{filter, result_summary, sections, ThemeCard, Tone};

fn card(label: &str, section: &str, formerly: &[&str], dark: bool) -> ThemeCard {
    ThemeCard {
        key: label.to_string(),
        label: label.to_string(),
        formerly: formerly.iter().map(|name| name.to_string()).collect(),
        section: section.to_string(),
        dark,
        swatches: vec![[0, 0, 0], [255, 255, 255]],
        custom: false,
    }
}

fn sample() -> Vec<ThemeCard> {
    vec![
        card("System default", "Standard", &[], true),
        card("Light", "Standard", &[], false),
        card("Slate Dark", "Dark", &["Nord", "One Dark"], true),
        card("Plum Dark", "Dark", &["Dracula"], true),
        card("Slate Light", "Light", &[], false),
        card("Brass Light", "Light", &["Solarized Light"], false),
        card("Seaside", "Your schemes", &[], true),
    ]
}

#[test]
fn an_unfiltered_gallery_shows_everything_in_catalog_order() {
    let cards = sample();
    let shown = filter(&cards, "", Tone::Any);
    assert_eq!(shown.len(), cards.len());
    let labels: Vec<&str> = shown.iter().map(|card| card.label.as_str()).collect();
    assert_eq!(labels[0], "System default");
    assert_eq!(labels[labels.len() - 1], "Seaside");
}

#[test]
fn the_tone_filter_answers_the_question_a_name_cannot() {
    // "I want a light one" is the most common way to narrow the schemes, and
    // the name of one somebody made need not tell.
    let cards = sample();
    let light = filter(&cards, "", Tone::Light);
    let labels: Vec<&str> = light.iter().map(|card| card.label.as_str()).collect();
    assert_eq!(labels, ["Light", "Slate Light", "Brass Light"]);
    let dark = filter(&cards, "", Tone::Dark);
    assert_eq!(dark.len(), cards.len() - light.len());
    for tone in Tone::ALL {
        assert!(!tone.label().is_empty(), "{tone:?} label");
    }
}

#[test]
fn every_term_has_to_hit_so_a_second_word_narrows() {
    let cards = sample();
    assert_eq!(filter(&cards, "slate", Tone::Any).len(), 2);
    let narrowed = filter(&cards, "slate light", Tone::Any);
    // If terms were OR-ed this would also match every other light scheme.
    assert_eq!(narrowed.len(), 1);
    assert_eq!(narrowed[0].label, "Slate Light");
}

#[test]
fn the_query_reaches_former_names_and_the_section() {
    let cards = sample();
    // Someone who used a scheme that is gone types the name they know.
    for (known, now) in [("dracula", "Plum Dark"), ("nord", "Slate Dark")] {
        let found = filter(&cards, known, Tone::Any);
        assert_eq!(found.len(), 1, "{known}");
        assert_eq!(found[0].label, now);
    }
    // And typing a section's name is a reasonable way to ask for all of it.
    assert_eq!(filter(&cards, "standard", Tone::Any).len(), 2);
    assert_eq!(filter(&cards, "yours", Tone::Any).len(), 0);
    assert_eq!(filter(&cards, "your schemes", Tone::Any).len(), 1);
}

#[test]
fn matching_ignores_case_and_surrounding_space() {
    let cards = sample();
    assert_eq!(filter(&cards, "  SEASIDE  ", Tone::Any).len(), 1);
    // Trimming to empty is the unfiltered case, not a query for the empty
    // string - which would match everything anyway, but by accident.
    assert_eq!(filter(&cards, "   ", Tone::Any).len(), cards.len());
}

#[test]
fn the_two_filters_compose() {
    let cards = sample();
    assert_eq!(filter(&cards, "slate", Tone::Light).len(), 1);
    assert!(filter(&cards, "seaside", Tone::Light).is_empty());
}

#[test]
fn sections_keep_the_catalogs_order_not_the_alphabet() {
    let cards = sample();
    let shown = filter(&cards, "", Tone::Any);
    let grouped = sections(&shown);
    let headings: Vec<&str> = grouped.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(headings, ["Standard", "Dark", "Light", "Your schemes"]);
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
    // "Dark" and "Your schemes" held only dark ones, so they are gone - and the
    // surviving sections are still in their catalog order.
    assert_eq!(headings, ["Standard", "Light"]);
}

#[test]
fn a_section_split_by_another_keeps_its_first_position() {
    // Defensive: the catalogs are grouped, but a custom scheme appended to the
    // end of a list must not make its section appear twice.
    let cards = vec![
        card("A", "First", &[], true),
        card("B", "Second", &[], true),
        card("C", "First", &[], true),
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
