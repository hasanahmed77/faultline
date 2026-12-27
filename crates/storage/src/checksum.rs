//! CRC-32, the checksum that zip files and Ethernet use.

/// Returns the checksum of several pieces of data, as if they were one.
///
/// Any change to a few neighbouring bits is always noticed. Other damage goes unnoticed about once in four
/// billion times.
pub fn crc32(pieces: &[&[u8]]) -> u32 {
    let mut crc = u32::MAX;
    for byte in pieces.iter().copied().flatten() {
        crc = TABLE[usize::from(crc as u8 ^ byte)] ^ (crc >> 8);
    }
    !crc
}

/// What each possible byte does to a checksum. The compiler works this out, so it costs nothing at run time.
const TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut crc = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[byte] = crc;
        byte += 1;
    }
    table
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The usual test values, so this is the same CRC-32 as everyone else's.
    #[test]
    fn it_matches_known_checksums() {
        assert_eq!(crc32(&[b"123456789"]), 0xCBF4_3926);
        let text = b"The quick brown fox jumps over the lazy dog";
        assert_eq!(crc32(&[text]), 0x414F_A339);
        assert_eq!(crc32(&[]), 0);
    }

    #[test]
    fn it_does_not_matter_how_the_data_is_split() {
        assert_eq!(crc32(&[b"1234", b"", b"56789"]), crc32(&[b"123456789"]));
    }
}
