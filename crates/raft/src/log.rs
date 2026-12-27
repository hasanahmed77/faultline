//! A server's list of changes, which knows what is not on disk yet.

use crate::{Index, LogEntry};

#[derive(Debug)]
pub struct Log<C> {
    entries: Vec<LogEntry<C>>,
    /// How many entries, from the start, are on disk and still the same there.
    saved: Index,
    /// Whether anything was removed or added since the last save.
    has_changed: bool,
}

impl<C> Log<C> {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            saved: 0,
            has_changed: false,
        }
    }

    pub fn entries(&self) -> &[LogEntry<C>] {
        &self.entries
    }

    pub fn len(&self) -> Index {
        self.entries.len()
    }

    /// Returns an entry by its number. The first is number 1.
    pub fn get(&self, index: Index) -> Option<&LogEntry<C>> {
        self.entries.get(index.checked_sub(1)?)
    }

    pub fn push(&mut self, entry: LogEntry<C>) {
        self.entries.push(entry);
        self.has_changed = true;
    }

    /// Removes every entry after `index`.
    pub fn truncate(&mut self, index: Index) {
        if index < self.len() {
            self.entries.truncate(index);
            self.saved = self.saved.min(index);
            self.has_changed = true;
        }
    }

    pub fn has_changed(&self) -> bool {
        self.has_changed
    }

    /// Returns how many entries on disk are still right, and the ones that must come after them. From then
    /// on, everything counts as saved.
    pub fn take_unsaved(&mut self) -> (Index, Vec<LogEntry<C>>)
    where
        C: Clone,
    {
        let unsaved = (self.saved, self.entries[self.saved..].to_vec());
        self.saved = self.len();
        self.has_changed = false;
        unsaved
    }
}
