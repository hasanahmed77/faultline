use super::*;

const RECORDS: [&[u8]; 4] = [b"vote for 2", b"", b"set balance 100", b"set name zary"];

/// Returns a file with these records, and where each one ends.
fn file(records: &[&[u8]]) -> (Vec<u8>, Vec<usize>) {
    let mut wal = Wal::default();
    let mut file = Vec::new();
    let mut ends = Vec::new();
    for record in records {
        file.extend(wal.add(record));
        assert_eq!(wal.end(), file.len());
        ends.push(file.len());
    }
    (file, ends)
}

#[test]
fn records_come_back_in_order() {
    let (file, _) = file(&RECORDS);
    let opened = Wal::open(&file).unwrap();

    assert_eq!(opened.records, RECORDS);
    assert_eq!(opened.wal.end(), file.len());
}

#[test]
fn an_empty_file_is_an_empty_log() {
    let opened = Wal::open(&[]).unwrap();
    assert_eq!(opened.records, Vec::<Vec<u8>>::new());
    assert_eq!(opened.wal, Wal::default());
}

#[test]
fn a_file_cut_at_any_byte_keeps_every_whole_record() {
    let (file, ends) = file(&RECORDS);
    for len in 0..=file.len() {
        let opened = Wal::open(&file[..len]).unwrap();
        let whole = ends.iter().filter(|end| **end <= len).count();
        assert_eq!(opened.records, RECORDS[..whole], "cut at {len}");
    }
}

#[test]
fn a_cut_log_can_be_continued() {
    let (mut file, ends) = file(&RECORDS);
    let mut opened = Wal::open(&file[..file.len() - 1]).unwrap();
    assert_eq!(opened.wal.end(), ends[2]);

    file.truncate(opened.wal.end());
    file.extend(opened.wal.add(b"another"));
    let records = Wal::open(&file).unwrap().records;
    assert_eq!(records[..3], RECORDS[..3]);
    assert_eq!(records[3], b"another");
}

/// Damage to the last record looks the same as a write that a crash stopped halfway. Damage to any other
/// can't come from a crash, so it must not pass silently.
#[test]
fn every_flipped_bit_is_noticed() {
    let (file, ends) = file(&RECORDS);
    for bit in 0..file.len() * 8 {
        let mut damaged = file.clone();
        damaged[bit / 8] ^= 1 << (bit % 8);
        let record = ends.iter().filter(|end| **end <= bit / 8).count();

        let result = Wal::open(&damaged);
        if record == RECORDS.len() - 1 {
            assert_eq!(result.unwrap().records, RECORDS[..record], "bit {bit}");
        } else {
            let at = if record == 0 { 0 } else { ends[record - 1] };
            assert_eq!(result, Err(Corrupt { at }), "bit {bit}");
        }
    }
}

#[test]
fn zeros_are_not_records() {
    let (mut file, _) = file(&RECORDS);
    file.extend([0; 100]);
    assert_eq!(Wal::open(&file).unwrap().records, RECORDS);
}

/// A client may store any bytes, even a copy of someone's log.
#[test]
fn a_half_written_record_that_contains_a_log_is_still_only_half_written() {
    let (inner, _) = file(&RECORDS);
    let (outer, ends) = file(&[b"first", &inner, b"cut"]);
    let mut torn = outer[..ends[1]].to_vec();
    torn[ends[0]] ^= 1;

    assert_eq!(Wal::open(&torn).unwrap().records, [b"first"]);
}

#[test]
fn an_error_says_where_the_damage_is() {
    let error = Corrupt { at: 42 };
    assert_eq!(error.to_string(), "the log is damaged at byte 42");
}
