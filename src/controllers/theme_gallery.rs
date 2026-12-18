//! What the theme pickers show: which schemes are offered, how they are
//! filtered, and how the result is described back to the user.
//!
//! There are two pickers - application chrome and terminal colors - and both
//! used to be a combo box listing every entry. At thirty-three chrome schemes
//! and thirty-eight terminal ones that is not a menu, it is a haystack: a flat
//! list of names, no way to narrow it, and no way to see what a scheme looks
//! like without selecting it and looking at the window.
//!
//! So a picker is a *gallery* of cards, and this module decides the contents:
//! the cards, the filter, the sections, and the sentence that says what the
//! filter did. The shell paints the swatches; every value it paints comes from
//! here.
//!
//! Colors are `[u8; 3]` sRGB triples, so none of this needs a display.

use crate::controllers::theme_palette::Rgb;

/// Whether the gallery is showing light schemes, dark ones, or both.
///
/// The single most common way someone narrows thirty-odd schemes is "I want a
/// light one", and it is the one question a name never answers - `Mostly
/// Bright` and `Dawn` sound alike and only one of them is light.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Tone {
    #[default]
    Any,
    Dark,
    Light,
}

impl Tone {
    pub const ALL: [Self; 3] = [Self::Any, Self::Dark, Self::Light];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Any => "All",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    /// Whether a scheme of this darkness is shown.
    pub const fn accepts(self, dark: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Dark => dark,
            Self::Light => !dark,
        }
    }
}

/// One selectable scheme, with everything the gallery draws and searches.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeCard {
    /// Stable identity, handed back when the card is picked. For chrome cards
    /// this is the theme's on-disk name or the custom scheme's name; for
    /// terminal cards it is the scheme name, which is also what `prefs.json`
    /// stores.
    pub key: String,
    /// What the card is called - a published scheme's name is used verbatim.
    pub label: String,
    /// Who published it, when the scheme is someone else's work. Shown on the
    /// card, because presenting an imported scheme as ours would be wrong and
    /// because the author is often how people remember it.
    pub author: Option<String>,
    /// Section heading this card sits under.
    pub section: String,
    pub dark: bool,
    /// The preview strip, in the order it is painted.
    pub swatches: Vec<Rgb>,
    /// A user-defined scheme, so the card offers Edit and Remove.
    pub custom: bool,
}

impl ThemeCard {
    /// Everything a query is matched against, lowercased once.
    ///
    /// The section is part of it on purpose: typing `collection` or `ported` is
    /// a reasonable way to ask for a whole family, and typing an author's name
    /// is how someone who knows the collection looks for their scheme.
    fn haystack(&self) -> String {
        let mut hay = self.label.to_lowercase();
        if let Some(author) = &self.author {
            hay.push(' ');
            hay.push_str(&author.to_lowercase());
        }
        hay.push(' ');
        hay.push_str(&self.section.to_lowercase());
        hay
    }

    /// Whether this card survives the filter.
    pub fn matches(&self, query: &str, tone: Tone) -> bool {
        if !tone.accepts(self.dark) {
            return false;
        }
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        // Every term must hit, so a second word narrows rather than widens -
        // `solarized light` should not also match every other light scheme.
        let hay = self.haystack();
        query.split_whitespace().all(|term| hay.contains(term))
    }
}

/// The cards the gallery shows, in catalog order.
pub fn filter<'a>(cards: &'a [ThemeCard], query: &str, tone: Tone) -> Vec<&'a ThemeCard> {
    cards
        .iter()
        .filter(|card| card.matches(query, tone))
        .collect()
}

/// Group filtered cards under their section headings.
///
/// Sections come out in the order their first card appears rather than sorted,
/// so the gallery keeps the catalog's deliberate order - stock, house, ports,
/// then the collection - instead of reordering itself alphabetically when a
/// filter empties a section.
pub fn sections<'a>(cards: &[&'a ThemeCard]) -> Vec<(String, Vec<&'a ThemeCard>)> {
    let mut out: Vec<(String, Vec<&'a ThemeCard>)> = Vec::new();
    for card in cards {
        match out.last_mut() {
            Some((section, bucket)) if *section == card.section => bucket.push(card),
            _ => {
                if let Some((_, bucket)) = out.iter_mut().find(|(name, _)| *name == card.section) {
                    // A section interrupted by another one keeps its first
                    // position rather than appearing twice.
                    bucket.push(card);
                } else {
                    out.push((card.section.clone(), vec![*card]));
                }
            }
        }
    }
    out
}

/// The line under the filter box saying what it did.
///
/// A gallery that silently shows nothing is indistinguishable from one that
/// failed, so the empty case names the filter and says how to clear it.
pub fn result_summary(total: usize, shown: usize, query: &str, tone: Tone, noun: &str) -> String {
    let query = query.trim();
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    if query.is_empty() && tone == Tone::Any {
        return format!("{total} {noun}{}", plural(total));
    }
    let mut filters = Vec::new();
    if !query.is_empty() {
        filters.push(format!("matching \u{201c}{query}\u{201d}"));
    }
    if tone != Tone::Any {
        filters.push(format!("{} only", tone.label().to_lowercase()));
    }
    let filters = filters.join(", ");
    if shown == 0 {
        format!("No {noun} {filters}. Clear the filter to see all {total}.")
    } else {
        format!("{shown} of {total} {noun}{} {filters}", plural(total))
    }
}
