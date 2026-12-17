//! UTF-8 agnostic parser implementation for SSE

// `EventStream` is generic so gets compiled in the crate using it. Without `#[inline]` on what it calls per line, anyone
// not using LTO pays for function calls that can't be optimised across, which is up to 40% of the time spent

use core::str::Utf8Error;

use bytes::{Buf, Bytes, BytesMut};

use crate::{
    constants::{CR, LF},
    str::Str,
};

/// A full line from an SSE stream
#[derive(Debug, Clone, Copy)]
pub enum RawEventLine<'a> {
    Comment, // we choose to ignore this since the OG code never uses it anyways
    Field {
        field_name: &'a [u8],
        field_value: Option<&'a [u8]>,
    },
    Empty,
}

/// Full line from an SSE stream, owned version of [RawEventLine]. Note: You probably want to [RawEventLineOwned::validate] these into [ValidatedEventLine]s
#[derive(Debug, Clone)]
pub enum RawEventLineOwned {
    Comment,
    Empty,
    Field {
        field_name: FieldName,
        field_value: Option<Bytes>,
    },
}

/// Valid field names according to [html.spec.whatwg.org](https://html.spec.whatwg.org/multipage/server-sent-events.html#event-stream-interpretation), invalid field names are thrown away into [FieldName::Ignored]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldName {
    Event,
    Data,
    Id,
    Retry,
    Ignored,
}

impl From<&[u8]> for FieldName {
    #[inline]
    fn from(value: &[u8]) -> Self {
        match value {
            b"event" => FieldName::Event,
            b"data" => FieldName::Data,
            b"id" => FieldName::Id,
            b"retry" => FieldName::Retry,
            _ => FieldName::Ignored,
        }
    }
}

/// Completely parsed SSE event line
#[derive(Debug, Clone)]
pub enum ValidatedEventLine {
    Comment,
    Empty,
    Field {
        field_name: FieldName,
        field_value: Option<Str>,
    },
}

impl RawEventLineOwned {
    #[inline]
    pub fn validate(self) -> Result<ValidatedEventLine, Utf8Error> {
        match self {
            RawEventLineOwned::Comment => Ok(ValidatedEventLine::Comment),
            RawEventLineOwned::Empty => Ok(ValidatedEventLine::Empty),
            RawEventLineOwned::Field {
                field_name,
                field_value,
            } => Ok(ValidatedEventLine::Field {
                field_name,
                field_value: field_value.map(Str::from_utf8).transpose()?,
            }),
        }
    }
}

/// Splits a slice at the next EOL bytes, scanning from `start`.
///
/// On success returns `Ok((line_end, rem_start))` where `line_end` is the non-inclusive end of
/// the line and `rem_start` is the inclusive start of the remainder.
///
/// On failure returns `Err(resume_from)` which is where you should resume scanning from in future to avoid re-scanning
#[inline]
pub(crate) fn find_eol(bytes: &[u8], start: usize) -> Result<(usize, usize), usize> {
    let relative_match = memchr::memchr2(CR, LF, &bytes[start..]).ok_or(bytes.len())?;
    let first_match = relative_match + start;

    match bytes[first_match] {
        LF => Ok((first_match, first_match + 1)),
        CR => {
            if first_match + 1 >= bytes.len() {
                return Err(first_match); // need more data to see if it's CRLF or just CR
            }

            // Cr lf
            if bytes[first_match + 1] == LF {
                Ok((first_match, first_match + 2))
            } else {
                // just cr
                Ok((first_match, first_match + 1))
            }
        }
        _ => unreachable!(),
    }
}

/// Splits a slice of bytes at the next EOL bytes. Returns None if more data is required to find the next EOL / an EOL byte is not found.
fn split_at_next_eol(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    find_eol(bytes, 0)
        .ok()
        .map(|(line_end, rem_start)| (&bytes[..line_end], &bytes[rem_start..]))
}

#[inline]
fn read_line(bytes: &[u8]) -> RawEventLine<'_> {
    match memchr::memchr(b':', bytes) {
        Some(colon_pos) => {
            if colon_pos == 0 {
                RawEventLine::Comment
            } else {
                let value = &bytes[colon_pos + 1..];
                // strip single leading space if present

                // ngl i found this syntax out from claude, pattern matching is crazy
                let value = match value {
                    [b' ', rest @ ..] => rest,
                    _ => value,
                };
                RawEventLine::Field {
                    field_name: &bytes[..colon_pos],
                    field_value: Some(value),
                }
            }
        }
        None => {
            if bytes.is_empty() {
                RawEventLine::Empty
            } else {
                RawEventLine::Field {
                    field_name: bytes,
                    field_value: None,
                }
            }
        }
    }
}

/// Tries to read the next [RawEventLine] from `bytes`. Returns [None] if `bytes` contains no complete EOL, this includes a slice ending in just cr as we are not yet sure if it's crlf or just a lone cr.
pub fn parse_line(bytes: &[u8]) -> Option<(RawEventLine<'_>, &[u8])> {
    let (line_to_read, next) = split_at_next_eol(bytes)?;
    Some((read_line(line_to_read), next))
}

/// Takes the line ending at `line_end` out of `buffer`, leaving it at `rem_start`.
///
/// Splitting or cloning [Bytes] costs an atomic operation each time, which is most of the cost of parsing a short line. So
/// everything we can do by borrowing happens first, and only the value gets split off.
#[inline]
fn take_line(buffer: &mut impl Buf, line_end: usize, rem_start: usize) -> RawEventLineOwned {
    // `Bytes` and `BytesMut` are contiguous so this is the entire buffer
    let (field_name, value_len) = match read_line(&buffer.chunk()[..line_end]) {
        RawEventLine::Field {
            field_name,
            field_value,
        } => (FieldName::from(field_name), field_value.map(<[u8]>::len)),
        RawEventLine::Comment => {
            buffer.advance(rem_start);
            return RawEventLineOwned::Comment;
        }
        RawEventLine::Empty => {
            buffer.advance(rem_start);
            return RawEventLineOwned::Empty;
        }
    };

    let Some(value_len) = value_len else {
        buffer.advance(rem_start);
        return RawEventLineOwned::Field {
            field_name,
            field_value: None,
        };
    };

    // the value is always the last part of the line
    buffer.advance(line_end - value_len);
    let field_value = buffer.copy_to_bytes(value_len); // doesn't copy for `Bytes` or `BytesMut`
    buffer.advance(rem_start - line_end);

    RawEventLineOwned::Field {
        field_name,
        field_value: Some(field_value),
    }
}

/// Reads the next [RawEventLineOwned] from the buffer, then advances the buffer past the corresponding EOL.
/// Returns [None] if the buffer contains no cr, lf or crlf. Additionally returns [None] if the buffer ends with a cr as it could end up being a crlf if more data is added.
///
/// `scan_from` adjusts where to start scanning from to prevent re-scanning of already checked bytes
#[inline]
pub fn parse_line_from_buffer(
    buffer: &mut BytesMut,
    scan_from: &mut usize,
) -> Option<RawEventLineOwned> {
    let (line_end, rem_start) = match find_eol(buffer, *scan_from) {
        Ok(eol) => eol,
        Err(resume_from) => {
            *scan_from = resume_from;
            return None;
        }
    };

    *scan_from = 0;

    Some(take_line(buffer, line_end, rem_start))
}

/// [parse_line_from_buffer] for an immutable buffer
#[inline]
pub fn parse_line_from_bytes(buffer: &mut Bytes) -> Option<RawEventLineOwned> {
    let (line_end, rem_start) = find_eol(buffer, 0).ok()?;
    Some(take_line(buffer, line_end, rem_start))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_same(borrowed: RawEventLine<'_>, owned: RawEventLineOwned, input: &[u8]) {
        match (borrowed, owned) {
            (RawEventLine::Comment, RawEventLineOwned::Comment)
            | (RawEventLine::Empty, RawEventLineOwned::Empty) => {}
            (
                RawEventLine::Field {
                    field_name,
                    field_value,
                },
                RawEventLineOwned::Field {
                    field_name: owned_name,
                    field_value: owned_value,
                },
            ) => {
                assert_eq!(FieldName::from(field_name), owned_name, "{input:?}");
                assert_eq!(field_value, owned_value.as_deref(), "{input:?}");
            }
            (borrowed, owned) => panic!("{borrowed:?} != {owned:?} for {input:?}"),
        }
    }

    /// Every combination of up to 5 of these tokens, read line by line by all three parsers
    #[test]
    fn owned_parsers_match_borrowed() {
        const TOKENS: [&[u8]; 8] = [b"data", b"id", b"x", b":", b" ", b"\r", b"\n", b"\xff"];
        let max_len = if cfg!(miri) { 2 } else { 5 };

        for len in 0..=max_len {
            for combination in 0..TOKENS.len().pow(len) {
                let mut input = BytesMut::new();
                for i in 0..len {
                    let token = combination / TOKENS.len().pow(i) % TOKENS.len();
                    input.extend_from_slice(TOKENS[token]);
                }
                let input = input.freeze();

                let mut borrowed = &input[..];
                let mut bytes = input.clone();
                let mut bytes_mut = BytesMut::from(&input[..]);
                while let Some((line, rest)) = parse_line(borrowed) {
                    borrowed = rest;
                    assert_same(line, parse_line_from_bytes(&mut bytes).unwrap(), &input);
                    assert_eq!(bytes, rest, "{input:?}");

                    let owned = parse_line_from_buffer(&mut bytes_mut, &mut 0).unwrap();
                    assert_same(line, owned, &input);
                    assert_eq!(bytes_mut, rest, "{input:?}");
                }
                assert!(parse_line_from_bytes(&mut bytes).is_none());
                assert!(parse_line_from_buffer(&mut bytes_mut, &mut 0).is_none());
            }
        }
    }

    #[test]
    fn values_are_not_copied() {
        let input = Bytes::from_static(b"data: hello\r\n");
        let mut buffers = (input.clone(), BytesMut::from(&input[..]));
        let expected = (buffers.0[6..].as_ptr(), buffers.1[6..].as_ptr());

        let lines = [
            (parse_line_from_bytes(&mut buffers.0), expected.0),
            (parse_line_from_buffer(&mut buffers.1, &mut 0), expected.1),
        ];
        for (line, expected) in lines {
            let Some(RawEventLineOwned::Field {
                field_name: FieldName::Data,
                field_value: Some(value),
            }) = line
            else {
                panic!("expected a data field, got {line:?}")
            };
            assert_eq!(value, "hello");
            assert_eq!(value.as_ptr(), expected);
        }
    }
}
