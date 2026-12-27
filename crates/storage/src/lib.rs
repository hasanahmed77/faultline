//! A write-ahead log: a file of records, from which a crash can take only what wasn't synced yet.
//!
//! This crate only turns records into bytes and back. Writing the bytes to a file and syncing it is up to
//! the caller. `docs/STORAGE.md` explains the format and what it can and can't notice.

mod checksum;
mod encode;

use std::error::Error;
use std::fmt;

use checksum::crc32;
pub use encode::Encode;

/// The length and the checksum, 4 bytes each, that come before every record.
const HEADER: usize = 8;

/// The end of a log, where the next record goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wal {
    end: usize,
}

/// A log that was read from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub wal: Wal,
    pub records: Vec<Vec<u8>>,
}

/// A record in the middle of the log is damaged. A crash can't have done that, so the disk is to blame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Corrupt {
    /// Where the damaged record starts.
    pub at: usize,
}

impl fmt::Display for Corrupt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the log is damaged at byte {}", self.at)
    }
}

impl Error for Corrupt {}

impl Wal {
    /// Reads every whole record in a file.
    ///
    /// A crash may have left part of a record at the end. It was never synced, so it is dropped. The caller
    /// must cut the file at [`Wal::end`] **and sync it** before adding to it. Otherwise, another crash could mix
    /// what was dropped with the next record, and the dropped one could come back.
    ///
    /// # Errors
    ///
    /// Fails if there is a good record after a bad one. A new record is written only once the one before it
    /// is synced, so the bad one was good once, and dropping it would lose data.
    pub fn open(file: &[u8]) -> Result<Opened, Corrupt> {
        let mut records = Vec::new();
        let mut end = 0;
        while let Some(record) = record_at(file, end) {
            records.push(record.to_vec());
            end += HEADER + record.len();
        }

        if (end + 1..file.len()).any(|place| record_at(file, place).is_some()) {
            return Err(Corrupt { at: end });
        }
        let wal = Wal { end };
        Ok(Opened { wal, records })
    }

    /// Returns the length of the log in bytes.
    pub fn end(&self) -> usize {
        self.end
    }

    /// Returns the bytes to add to the file for a new record.
    ///
    /// The caller must write **and sync** them before it adds another record, and before it tells anyone that
    /// the record is safe.
    ///
    /// # Panics
    ///
    /// Panics if the record is 4 GiB or longer.
    pub fn add(&mut self, record: &[u8]) -> Vec<u8> {
        let len = u32::try_from(record.len()).expect("a record must be shorter than 4 GiB");
        let checksum = checksum(self.end, record).to_le_bytes();
        self.end += HEADER + record.len();
        [&len.to_le_bytes(), &checksum, record].concat()
    }
}

/// Returns the record that starts at `place`, if there is a whole and undamaged one.
fn record_at(file: &[u8], place: usize) -> Option<&[u8]> {
    let (len, rest) = file.get(place..)?.split_first_chunk::<4>()?;
    let (expected, rest) = rest.split_first_chunk::<4>()?;
    let record = rest.get(..u32::from_le_bytes(*len) as usize)?;
    let is_good = checksum(place, record) == u32::from_le_bytes(*expected);
    is_good.then_some(record)
}

/// The checksum covers the record's place in the file too. So bytes that look like a record, such as a value
/// that holds a copy of one, don't count unless they are where that record belongs. The length isn't covered,
/// because a wrong length means checking the wrong bytes, and that fails too.
fn checksum(place: usize, record: &[u8]) -> u32 {
    let place = (place as u64).to_le_bytes();
    crc32(&[&place, record])
}

#[cfg(test)]
mod tests;
