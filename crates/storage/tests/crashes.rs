//! Writes to a disk that keeps crashing, and checks that nothing safe is ever lost.

use faultline_sim::disk::File;
use faultline_sim::rng::Rng;
use faultline_sim::seeds::seeds;
use faultline_storage::Wal;

#[test]
fn synced_records_survive_any_number_of_crashes() {
    let (mut survived, mut dropped, mut cut_off) = (0, 0, 0);
    for seed in seeds(0..2_000) {
        let mut rng = Rng::new(seed);
        let mut file = File::default();
        let mut wal = Wal::default();
        let mut safe: Vec<Vec<u8>> = Vec::new();

        for _ in 0..20 {
            for _ in 0..rng.below(4) {
                let record = random_record(&mut rng);
                file.append(&wal.add(&record));
                file.sync();
                safe.push(record);
            }

            // The power fails before this record is synced.
            let unsafe_record = random_record(&mut rng);
            file.append(&wal.add(&unsafe_record));
            file.crash(&mut rng);

            let mut is_safe = false;
            loop {
                let opened = Wal::open(file.contents()).unwrap_or_else(|error| {
                    panic!("seed {seed}: a crash was taken for damage: {error}")
                });
                if !is_safe && opened.records.len() > safe.len() {
                    // It got to the disk after all. That's fine, as long as it's whole.
                    safe.push(unsafe_record.clone());
                    is_safe = true;
                }
                assert!(opened.records == safe, "seed {seed}: the records differ");

                wal = opened.wal;
                if file.contents().len() > wal.end() {
                    cut_off += 1;
                    file.truncate(wal.end());
                    // The power can fail during the clean-up too.
                    if rng.chance(50) {
                        file.crash(&mut rng);
                        continue;
                    }
                    file.sync();
                }
                break;
            }
            if is_safe {
                survived += 1;
            } else {
                dropped += 1;
            }
        }
    }
    // Make sure that every kind of ending really happens.
    for count in [survived, dropped, cut_off] {
        assert!(count > 5_000, "{survived} {dropped} {cut_off}");
    }
}

/// Mostly small records, and some that are longer than a sector of the disk.
fn random_record(rng: &mut Rng) -> Vec<u8> {
    let longest = if rng.chance(70) { 50 } else { 2_000 };
    let len = rng.below(longest);
    (0..len).map(|_| rng.next_u64() as u8).collect()
}
