//! The binary protocol accepted on stdin.
//!
//! Every record is `[kind: u8][payload_len: u32 little-endian][payload]`.
//! The length bound is deliberately enforced before allocation.

use std::io::{self, Read};

use thiserror::Error;

/// A generous upper bound that still prevents an untrusted stream from causing an
/// effectively unbounded allocation. Pixel data should be split into records.
pub const MAX_PAYLOAD_LEN: usize = 16 * 1024 * 1024;
pub const HEADER_LEN: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BusOp {
    Command(Vec<u8>),
    Data(Vec<u8>),
    ResetAssert,
    ResetRelease,
    CsAssert,
    CsRelease,
    /// Number of serial clock edges requested by the host.
    Read {
        clocks: u32,
    },
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("I/O error while reading a protocol record: {0}")]
    Io(#[from] io::Error),
    #[error("unknown record kind {0}")]
    UnknownKind(u8),
    #[error("payload length {length} exceeds the {maximum}-byte limit")]
    PayloadTooLarge { length: u32, maximum: usize },
    #[error("record kind {kind} requires an empty payload, got {length} bytes")]
    PinPayload { kind: u8, length: usize },
    #[error("Read requires exactly four payload bytes, got {0}")]
    ReadPayload(usize),
    #[error("truncated protocol header ({received} of {HEADER_LEN} bytes)")]
    TruncatedHeader { received: usize },
    #[error("truncated protocol payload ({received} of {expected} bytes)")]
    TruncatedPayload { received: usize, expected: usize },
}

/// Decode one already-buffered frame.
pub fn decode_frame(kind: u8, payload: Vec<u8>) -> Result<BusOp, ProtocolError> {
    if payload.len() > MAX_PAYLOAD_LEN {
        return Err(ProtocolError::PayloadTooLarge {
            length: u32::try_from(payload.len()).unwrap_or(u32::MAX),
            maximum: MAX_PAYLOAD_LEN,
        });
    }

    match kind {
        0 => Ok(BusOp::Command(payload)),
        1 => Ok(BusOp::Data(payload)),
        2..=5 if !payload.is_empty() => Err(ProtocolError::PinPayload {
            kind,
            length: payload.len(),
        }),
        2 => Ok(BusOp::ResetAssert),
        3 => Ok(BusOp::ResetRelease),
        4 => Ok(BusOp::CsAssert),
        5 => Ok(BusOp::CsRelease),
        6 if payload.len() != 4 => Err(ProtocolError::ReadPayload(payload.len())),
        6 => Ok(BusOp::Read {
            clocks: u32::from_le_bytes(payload.try_into().expect("length checked")),
        }),
        other => Err(ProtocolError::UnknownKind(other)),
    }
}

/// Stateful framed reader. A clean EOF between records returns `Ok(None)`;
/// EOF in either the header or payload is an error.
pub struct ProtocolReader<R> {
    inner: R,
}

impl<R: Read> ProtocolReader<R> {
    pub const fn new(inner: R) -> Self {
        Self { inner }
    }

    pub fn next_record(&mut self) -> Result<Option<BusOp>, ProtocolError> {
        let mut header = [0_u8; HEADER_LEN];
        let received = read_up_to(&mut self.inner, &mut header)?;
        if received == 0 {
            return Ok(None);
        }
        if received != HEADER_LEN {
            return Err(ProtocolError::TruncatedHeader { received });
        }

        let payload_len_u32 = u32::from_le_bytes(header[1..].try_into().expect("fixed slice"));
        let payload_len = usize::try_from(payload_len_u32).expect("u32 fits supported targets");
        if payload_len > MAX_PAYLOAD_LEN {
            return Err(ProtocolError::PayloadTooLarge {
                length: payload_len_u32,
                maximum: MAX_PAYLOAD_LEN,
            });
        }

        let mut payload = vec![0; payload_len];
        let received = read_up_to(&mut self.inner, &mut payload)?;
        if received != payload_len {
            return Err(ProtocolError::TruncatedPayload {
                received,
                expected: payload_len,
            });
        }
        decode_frame(header[0], payload).map(Some)
    }

    pub fn into_inner(self) -> R {
        self.inner
    }
}

fn read_up_to(reader: &mut impl Read, destination: &mut [u8]) -> io::Result<usize> {
    let mut received = 0;
    while received < destination.len() {
        match reader.read(&mut destination[received..]) {
            Ok(0) => break,
            Ok(count) => received += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(received)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
        let mut bytes = vec![kind];
        bytes.extend(u32::try_from(payload.len()).unwrap().to_le_bytes());
        bytes.extend(payload);
        bytes
    }

    #[test]
    fn parses_all_record_kinds() {
        let records = [
            frame(0, &[0x2a]),
            frame(1, &[1, 2]),
            frame(2, &[]),
            frame(3, &[]),
            frame(4, &[]),
            frame(5, &[]),
            frame(6, &17_u32.to_le_bytes()),
        ]
        .concat();
        let mut reader = ProtocolReader::new(Cursor::new(records));
        assert_eq!(
            reader.next_record().unwrap(),
            Some(BusOp::Command(vec![0x2a]))
        );
        assert_eq!(reader.next_record().unwrap(), Some(BusOp::Data(vec![1, 2])));
        assert_eq!(reader.next_record().unwrap(), Some(BusOp::ResetAssert));
        assert_eq!(reader.next_record().unwrap(), Some(BusOp::ResetRelease));
        assert_eq!(reader.next_record().unwrap(), Some(BusOp::CsAssert));
        assert_eq!(reader.next_record().unwrap(), Some(BusOp::CsRelease));
        assert_eq!(
            reader.next_record().unwrap(),
            Some(BusOp::Read { clocks: 17 })
        );
        assert_eq!(reader.next_record().unwrap(), None);
    }

    #[test]
    fn rejects_nonempty_pin_and_wrong_read_lengths() {
        assert!(matches!(
            decode_frame(2, vec![0]),
            Err(ProtocolError::PinPayload { .. })
        ));
        assert!(matches!(
            decode_frame(6, vec![0; 3]),
            Err(ProtocolError::ReadPayload(3))
        ));
    }

    #[test]
    fn reports_truncation_and_bounds_before_allocation() {
        let mut reader = ProtocolReader::new(Cursor::new(vec![0, 1]));
        assert!(matches!(
            reader.next_record(),
            Err(ProtocolError::TruncatedHeader { .. })
        ));

        let mut oversized = vec![1];
        oversized.extend((MAX_PAYLOAD_LEN as u32 + 1).to_le_bytes());
        let mut reader = ProtocolReader::new(Cursor::new(oversized));
        assert!(matches!(
            reader.next_record(),
            Err(ProtocolError::PayloadTooLarge { .. })
        ));
    }

    #[test]
    fn tolerates_short_underlying_reads() {
        struct OneByte(Cursor<Vec<u8>>);
        impl Read for OneByte {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                let length = buffer.len().min(1);
                self.0.read(&mut buffer[..length])
            }
        }
        let mut reader = ProtocolReader::new(OneByte(Cursor::new(frame(1, &[4, 5]))));
        assert_eq!(reader.next_record().unwrap(), Some(BusOp::Data(vec![4, 5])));
    }
}
