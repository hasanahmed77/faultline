//! Turns values into bytes for a record, and back.

/// A value that can be stored in a record.
///
/// The bytes don't say what type they are, so they must be read back as the type that wrote them.
pub trait Encode: Sized {
    /// Adds this value's bytes to the end of `out`.
    fn encode(&self, out: &mut Vec<u8>);

    /// Takes a value from the front of `input`, or returns `None` if the bytes make no sense.
    fn decode(input: &mut &[u8]) -> Option<Self>;

    fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.encode(&mut bytes);
        bytes
    }

    /// Reads a value that takes up all of `bytes`.
    fn from_bytes(mut bytes: &[u8]) -> Option<Self> {
        let value = Self::decode(&mut bytes)?;
        bytes.is_empty().then_some(value)
    }
}

impl Encode for () {
    fn encode(&self, _: &mut Vec<u8>) {}

    fn decode(_: &mut &[u8]) -> Option<Self> {
        Some(())
    }
}

impl Encode for u8 {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(*self);
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        input.split_off_first().copied()
    }
}

impl Encode for u32 {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend(self.to_le_bytes());
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        let (bytes, rest) = input.split_first_chunk()?;
        *input = rest;
        Some(Self::from_le_bytes(*bytes))
    }
}

impl Encode for u64 {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend(self.to_le_bytes());
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        let (bytes, rest) = input.split_first_chunk()?;
        *input = rest;
        Some(Self::from_le_bytes(*bytes))
    }
}

/// Always 8 bytes, so that a file means the same on every kind of computer.
impl Encode for usize {
    fn encode(&self, out: &mut Vec<u8>) {
        (*self as u64).encode(out);
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        u64::decode(input)?.try_into().ok()
    }
}

/// The length, and then the text.
impl Encode for String {
    fn encode(&self, out: &mut Vec<u8>) {
        self.len().encode(out);
        out.extend(self.as_bytes());
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        let len = usize::decode(input)?;
        let text = input.split_off(..len)?;
        Self::from_utf8(text.to_vec()).ok()
    }
}

/// 0 for `None`, or 1 and then the value.
impl<T: Encode> Encode for Option<T> {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            None => out.push(0),
            Some(value) => {
                out.push(1);
                value.encode(out);
            }
        }
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        match u8::decode(input)? {
            0 => Some(None),
            1 => T::decode(input).map(Some),
            _ => None,
        }
    }
}

/// The number of items, and then each item.
impl<T: Encode> Encode for Vec<T> {
    fn encode(&self, out: &mut Vec<u8>) {
        self.len().encode(out);
        for item in self {
            item.encode(out);
        }
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        let len = usize::decode(input)?;
        (0..len).map(|_| T::decode(input)).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Debug;

    use super::*;

    /// Checks that a value survives the round trip, and that no shorter or longer bytes are accepted.
    fn check<T: Encode + PartialEq + Debug>(value: T) {
        let mut bytes = value.to_bytes();
        assert_eq!(T::from_bytes(&bytes).as_ref(), Some(&value));
        for len in 0..bytes.len() {
            assert_eq!(T::from_bytes(&bytes[..len]), None, "{value:?} cut at {len}");
        }
        bytes.push(0);
        assert_eq!(T::from_bytes(&bytes), None, "{value:?} with an extra byte");
    }

    #[test]
    fn values_come_back_the_same() {
        check(());
        check(7_u8);
        check(u32::MAX);
        check(u64::MAX - 1);
        check(usize::MAX);
        check("naïve ✓".to_string());
        check(String::new());
        check(None::<u32>);
        check(Some(5_u32));
        check(vec![Some("a".to_string()), None]);
    }

    #[test]
    fn bytes_that_make_no_sense_are_refused() {
        assert_eq!(Option::<()>::from_bytes(&[2]), None);
        let mut not_text = 1_usize.to_bytes();
        not_text.push(0xFF);
        assert_eq!(String::from_bytes(&not_text), None);
        // A huge length must not be trusted.
        assert_eq!(String::from_bytes(&usize::MAX.to_bytes()), None);
        assert_eq!(Vec::<u8>::from_bytes(&usize::MAX.to_bytes()), None);
    }
}
