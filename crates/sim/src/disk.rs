//! A file on a disk that can lose, cut and scramble whatever wasn't synced.

use crate::rng::Rng;

/// Disks write whole sectors. In a crash, each sector has its own fate.
pub const SECTOR: usize = 512;

/// A file whose changes are safe only after a [`File::sync`], as on a real computer.
#[derive(Debug, Clone, Default)]
pub struct File {
    /// What a program sees when it reads the file.
    written: Vec<u8>,
    /// What is certain to survive a crash.
    synced: Vec<u8>,
    /// Whether bytes were removed since the last sync.
    is_cut: bool,
}

impl File {
    pub fn contents(&self) -> &[u8] {
        &self.written
    }

    /// Adds bytes to the end.
    ///
    /// # Panics
    ///
    /// Panics if bytes were removed and the file wasn't synced since. A crash could then mix the removed bytes
    /// with the new ones, and bring back a record that was dropped.
    pub fn append(&mut self, bytes: &[u8]) {
        assert!(!self.is_cut, "sync after removing bytes, before adding any");
        self.written.extend_from_slice(bytes);
    }

    /// Removes everything after the first `len` bytes.
    pub fn truncate(&mut self, len: usize) {
        self.is_cut |= len < self.written.len();
        self.written.truncate(len);
    }

    /// Waits until everything so far is safely on the disk.
    pub fn sync(&mut self) {
        self.synced.clone_from(&self.written);
        self.is_cut = false;
    }

    /// Cuts the power. Bytes that have changed since the last sync may be new, old or nonsense, and the file
    /// may end anywhere between its old and its new length. Bytes that haven't changed are safe.
    pub fn crash(&mut self, rng: &mut Rng) {
        let survivor = match rng.below(4) {
            0 => self.synced.clone(),
            1 => self.written.clone(),
            _ => self.torn(rng),
        };
        self.synced.clone_from(&survivor);
        self.written = survivor;
        self.is_cut = false;
    }

    fn torn(&self, rng: &mut Rng) -> Vec<u8> {
        let shortest = self.synced.len().min(self.written.len());
        let longest = self.synced.len().max(self.written.len());
        let len = shortest + rng.below((longest - shortest) as u64 + 1) as usize;

        let mut torn = Vec::with_capacity(len);
        while torn.len() < len {
            let fate = rng.below(4);
            let sector_end = (torn.len() + SECTOR).min(len);
            for index in torn.len()..sector_end {
                let (old, new) = (self.synced.get(index), self.written.get(index));
                let nonsense = rng.next_u64() as u8;
                torn.push(match (old, new) {
                    (Some(old), Some(new)) if old == new => *old,
                    // A sector that was never written holds zeros.
                    _ if fate == 0 => old.copied().unwrap_or(0),
                    _ if fate == 1 => nonsense,
                    _ => new.or(old).copied().unwrap_or(0),
                });
            }
        }
        torn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with `synced` bytes of 1 that are safe, followed by `unsynced` bytes of 2 that aren't.
    fn file(synced: usize, unsynced: usize) -> File {
        let mut file = File::default();
        file.append(&vec![1; synced]);
        file.sync();
        file.append(&vec![2; unsynced]);
        file
    }

    #[test]
    fn synced_bytes_always_survive() {
        for seed in 0..1_000 {
            let mut file = file(700, 2_000);
            file.crash(&mut Rng::new(seed));

            assert_eq!(file.contents()[..700], [1; 700], "seed {seed}");
            assert!(file.contents().len() <= 2_700, "seed {seed}");
        }
    }

    #[test]
    fn unsynced_bytes_can_survive_vanish_be_cut_or_be_damaged() {
        let (mut whole, mut gone, mut cut, mut damaged) = (0, 0, 0, 0);
        for seed in 0..1_000 {
            let mut file = file(700, 2_000);
            file.crash(&mut Rng::new(seed));
            let rest = &file.contents()[700..];
            if rest.iter().any(|byte| *byte != 2) {
                damaged += 1;
            } else if rest.len() == 2_000 {
                whole += 1;
            } else if rest.is_empty() {
                gone += 1;
            } else {
                cut += 1;
            }
        }
        for count in [whole, gone, cut, damaged] {
            assert!(count > 50, "{whole} {gone} {cut} {damaged}");
        }
    }

    #[test]
    fn a_later_part_of_a_write_can_survive_without_an_earlier_part() {
        let lost_the_start = |seed| {
            let mut file = file(0, 2_000);
            file.crash(&mut Rng::new(seed));
            let bytes = file.contents();
            bytes.first() == Some(&0) && bytes.contains(&2)
        };
        assert!((0..1_000).any(lost_the_start));
    }

    #[test]
    fn removing_bytes_is_not_safe_until_synced_either() {
        let is_back = |seed| {
            let mut file = file(700, 0);
            file.truncate(100);
            assert_eq!(file.contents().len(), 100);
            file.crash(&mut Rng::new(seed));
            assert_eq!(file.contents()[..100], [1; 100]);
            file.contents().len() == 700
        };
        assert!((0..100).any(is_back));
    }

    #[test]
    fn a_cut_must_be_synced_before_anything_is_added() {
        let mut file = file(700, 0);
        file.truncate(700);
        file.append(&[1]); // Nothing was removed, so this is fine.
        file.truncate(100);
        file.sync();
        file.append(&[1]);

        file.truncate(50);
        let add = std::panic::AssertUnwindSafe(|| file.append(&[1]));
        assert!(std::panic::catch_unwind(add).is_err());
    }

    #[test]
    fn the_same_seed_gives_the_same_damage() {
        let crash = |seed| {
            let mut file = file(700, 2_000);
            file.crash(&mut Rng::new(seed));
            file.written
        };
        assert!((0..100).all(|seed| crash(seed) == crash(seed)));
    }
}
