//! How requests are stored on disk.

use faultline_storage::Encode;

use crate::{Command, Operation, Request};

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

const REQUEST: u8 = 0;
const NEW_LEADER: u8 = 1;

impl Encode for Command {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Command::Request(request) => {
                REQUEST.encode(out);
                request.encode(out);
            }
            Command::NewLeader => NEW_LEADER.encode(out),
        }
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        match u8::decode(input)? {
            REQUEST => Request::decode(input).map(Command::Request),
            NEW_LEADER => Some(Command::NewLeader),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faultline_sim::node::NodeId;

    #[test]
    fn commands_come_back_the_same() {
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
            let command = Command::Request(request);
            assert_eq!(Command::from_bytes(&command.to_bytes()), Some(command));
        }
        let blank = Command::NewLeader;
        assert_eq!(Command::from_bytes(&blank.to_bytes()), Some(blank));
        assert_eq!(Operation::from_bytes(&[2]), None);
        assert_eq!(Command::from_bytes(&[2]), None);
    }
}
