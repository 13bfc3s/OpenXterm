//! Which entries of a file listing are selected, for acting on several at
//! once: dragging them into a folder, deleting them, downloading them.
//!
//! Clicks follow the file-manager convention. A plain click selects one entry,
//! Ctrl+click adds or removes one, and Shift+click selects the run from the
//! last plain or Ctrl click (the anchor) to the clicked entry. Entries are
//! named, not indexed, so a listing that refreshes underneath keeps what was
//! selected wherever it now sits.

/// How a click on an entry changes the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickKind {
    /// Select just this entry.
    Replace,
    /// Add or remove this entry, keeping the rest.
    Toggle,
    /// Select from the anchor to this entry.
    Extend,
}

impl ClickKind {
    /// The kind of click the held modifiers ask for. Shift wins over Ctrl,
    /// as it does in most file managers.
    pub fn from_modifiers(ctrl: bool, shift: bool) -> Self {
        if shift {
            Self::Extend
        } else if ctrl {
            Self::Toggle
        } else {
            Self::Replace
        }
    }
}

/// The selected entries of one listing, in listing order once
/// [`MultiSelect::retain_listed`] has run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MultiSelect {
    selected: Vec<String>,
    anchor: Option<String>,
    /// The row the keyboard is on: the last one clicked or moved to.
    cursor: Option<String>,
}

impl MultiSelect {
    /// Apply a click on `name`, with `order` the entries as listed.
    pub fn click(&mut self, name: &str, kind: ClickKind, order: &[&str]) {
        self.cursor = Some(name.to_string());
        match kind {
            ClickKind::Replace => {
                self.selected = vec![name.to_string()];
                self.anchor = Some(name.to_string());
            }
            ClickKind::Toggle => {
                if let Some(index) = self.selected.iter().position(|known| known == name) {
                    self.selected.remove(index);
                } else {
                    self.selected.push(name.to_string());
                }
                self.anchor = Some(name.to_string());
            }
            ClickKind::Extend => {
                let anchor = self.anchor.clone().unwrap_or_else(|| name.to_string());
                let position = |wanted: &str| order.iter().position(|listed| *listed == wanted);
                match (position(&anchor), position(name)) {
                    (Some(from), Some(to)) => {
                        let (low, high) = if from <= to { (from, to) } else { (to, from) };
                        self.selected = order[low..=high]
                            .iter()
                            .map(|listed| listed.to_string())
                            .collect();
                    }
                    // The anchor is no longer listed: start again from here.
                    _ => {
                        self.selected = vec![name.to_string()];
                        self.anchor = Some(name.to_string());
                    }
                }
            }
        }
        self.sort_by(order);
    }

    /// Select every listed entry.
    pub fn select_all(&mut self, order: &[&str]) {
        self.selected = order.iter().map(|name| name.to_string()).collect();
        self.anchor = order.first().map(|name| name.to_string());
    }

    /// Drop entries no longer listed, and put the rest in listing order.
    pub fn retain_listed(&mut self, order: &[&str]) {
        self.selected.retain(|name| order.contains(&name.as_str()));
        if self
            .anchor
            .as_deref()
            .is_some_and(|anchor| !order.contains(&anchor))
        {
            self.anchor = None;
        }
        if self
            .cursor
            .as_deref()
            .is_some_and(|cursor| !order.contains(&cursor))
        {
            self.cursor = None;
        }
        self.sort_by(order);
    }

    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }

    /// The row the keyboard is on, while it is still listed.
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }

    /// Move the keyboard cursor, selecting the row it lands on, or with
    /// `extend` the run from the anchor to it, as Shift+click does. Returns
    /// the row it landed on.
    pub fn step(
        &mut self,
        to: crate::controllers::listing_keys::Move,
        extend: bool,
        order: &[&str],
    ) -> Option<String> {
        let from = self
            .cursor
            .as_deref()
            .and_then(|cursor| order.iter().position(|listed| *listed == cursor));
        let target = crate::controllers::listing_keys::move_target(from, to, order.len())?;
        let name = order[target];
        let kind = if extend {
            ClickKind::Extend
        } else {
            ClickKind::Replace
        };
        self.click(name, kind, order);
        Some(name.to_string())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.selected.iter().any(|known| known == name)
    }

    /// The selected names.
    pub fn names(&self) -> &[String] {
        &self.selected
    }

    /// What a drag that starts on `name` carries: the whole selection when
    /// `name` is part of it, otherwise `name` alone.
    pub fn dragged_from(&self, name: &str) -> Vec<String> {
        if self.contains(name) {
            self.selected.clone()
        } else {
            vec![name.to_string()]
        }
    }

    /// The one selected entry, when exactly one is.
    pub fn single(&self) -> Option<&str> {
        match self.selected.as_slice() {
            [only] => Some(only),
            _ => None,
        }
    }

    fn sort_by(&mut self, order: &[&str]) {
        self.selected.sort_by_key(|name| {
            order
                .iter()
                .position(|listed| listed == name)
                .unwrap_or(usize::MAX)
        });
    }
}
