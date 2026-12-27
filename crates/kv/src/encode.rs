//! How requests are stored on disk.

use faultline_storage::Encode;

use crate::{Operation, Request};

const SET: u8 = 0;
const GET: u8 = 1;

impl Encode for Operation {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Operation::Set { key, value } => {
                SET.encode(out);
                key.encode(out);
                value.encode(out);
            }
            Operation::Get { key } => {
                GET.encode(out);
                key.encode(out);
            }
        }
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        match u8::decode(input)? {
            SET => Some(Operation::Set {
                key: Encode::decode(input)?,
                value: Encode::decode(input)?,
            }),
            GET => Some(Operation::Get {
                key: Encode::decode(input)?,
            }),
            _ => None,
        }
    }
}

impl Encode for Request {
    fn encode(&self, out: &mut Vec<u8>) {
        self.client.encode(out);
        self.number.encode(out);
        self.operation.encode(out);
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            client: Encode::decode(input)?,
            number: Encode::decode(input)?,
            operation: Encode::decode(input)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faultline_sim::node::NodeId;

    #[test]
    fn requests_come_back_the_same() {
        let (key, value) = ("balance".to_string(), "100".to_string());
        for operation in [
            Operation::Set {
                key: key.clone(),
                value,
            },
            Operation::Get { key },
        ] {
            let request = Request {
                client: NodeId(7),
                number: 42,
                operation,
            };
            assert_eq!(Request::from_bytes(&request.to_bytes()), Some(request));
        }
        assert_eq!(Operation::from_bytes(&[2]), None);
    }
}
