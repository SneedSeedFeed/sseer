//! Representation of SSE events based primarily off <https://html.spec.whatwg.org/multipage/server-sent-events.html>

use core::time::Duration;

use bytes_utils::{Str, StrMut};

/// Event with immutable fields
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Event {
    pub event: Str,
    pub data: Str,
    pub id: Str,
    pub retry: Option<Duration>,
}

#[cfg(feature = "serde")]
impl serde_core::Serialize for Event {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde_core::Serializer,
    {
        use serde_core::ser::SerializeStruct;

        let mut map = serializer.serialize_struct("Event", 4)?;
        map.serialize_field("event", &self.event)?;
        map.serialize_field("data", &self.data)?;
        map.serialize_field("id", &self.id)?;
        map.serialize_field("retry", &self.retry)?;
        map.end()
    }
}

#[cfg(feature = "serde")]
impl<'de> serde_core::Deserialize<'de> for Event {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde_core::Deserializer<'de>,
    {
        struct Vis;
        impl<'de> serde_core::de::Visitor<'de> for Vis {
            type Value = Event;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("struct \"Event\"")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde_core::de::SeqAccess<'de>,
            {
                struct Exp;
                impl serde_core::de::Expected for Exp {
                    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                        formatter.write_str("sequence of at least length 3")
                    }
                }

                let ev = Event {
                    event: seq.next_element()?.ok_or_else(|| {
                        <A::Error as serde_core::de::Error>::invalid_length(0, &Exp)
                    })?,
                    data: seq.next_element()?.ok_or_else(|| {
                        <A::Error as serde_core::de::Error>::invalid_length(1, &Exp)
                    })?,
                    id: seq.next_element()?.ok_or_else(|| {
                        <A::Error as serde_core::de::Error>::invalid_length(2, &Exp)
                    })?,
                    retry: seq.next_element::<Option<Duration>>()?.flatten(),
                };

                Ok(ev)
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde_core::de::MapAccess<'de>,
            {
                use serde_core::de::Error;

                enum Field {
                    Event,
                    Data,
                    Id,
                    Retry,
                    Ignored,
                }

                macro_rules! visit_num {
                    ($num:ident) => {
                        Ok(match $num {
                            0 => Field::Event,
                            1 => Field::Data,
                            2 => Field::Id,
                            3 => Field::Retry,
                            _ => Field::Ignored,
                        })
                    };
                }
                impl<'de> serde_core::Deserialize<'de> for Field {
                    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
                    where
                        D: serde_core::Deserializer<'de>,
                    {
                        struct Vis;
                        impl<'de> serde_core::de::Visitor<'de> for Vis {
                            type Value = Field;

                            fn expecting(
                                &self,
                                formatter: &mut std::fmt::Formatter,
                            ) -> std::fmt::Result {
                                formatter.write_str("an identifier")
                            }

                            fn visit_u8<E>(self, v: u8) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_u16<E>(self, v: u16) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_u32<E>(self, v: u32) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_u128<E>(self, v: u128) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_i8<E>(self, v: i8) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_i16<E>(self, v: i16) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_i32<E>(self, v: i32) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_i128<E>(self, v: i128) -> Result<Self::Value, E>
                            where
                                E: Error,
                            {
                                visit_num!(v)
                            }

                            fn visit_str<E: Error>(self, v: &str) -> Result<Field, E> {
                                self.visit_bytes(v.as_bytes())
                            }

                            fn visit_bytes<E: Error>(self, v: &[u8]) -> Result<Field, E> {
                                Ok(match v {
                                    b"event" => Field::Event,
                                    b"data" => Field::Data,
                                    b"id" => Field::Id,
                                    b"retry" => Field::Retry,
                                    _ => Field::Ignored,
                                })
                            }
                        }
                        deserializer.deserialize_identifier(Vis)
                    }
                }

                let mut event: Option<Str> = None;
                let mut data: Option<Str> = None;
                let mut id: Option<Str> = None;
                let mut retry: Option<Option<Duration>> = None;

                while let Some(key) = map.next_key::<Field>()? {
                    match key {
                        Field::Event => {
                            if event.is_some() {
                                return Err(A::Error::duplicate_field("event"));
                            }
                            event = Some(map.next_value()?)
                        }

                        Field::Data => {
                            if data.is_some() {
                                return Err(A::Error::duplicate_field("data"));
                            }
                            data = Some(map.next_value()?)
                        }
                        Field::Id => {
                            if id.is_some() {
                                return Err(A::Error::duplicate_field("id"));
                            }

                            id = Some(map.next_value()?)
                        }
                        Field::Retry => {
                            if retry.is_some() {
                                return Err(A::Error::duplicate_field("retry"));
                            }
                            retry = Some(map.next_value()?)
                        }
                        Field::Ignored => {
                            map.next_value::<serde_core::de::IgnoredAny>()?;
                        }
                    }
                }

                Ok(Event {
                    event: event.ok_or_else(|| A::Error::missing_field("event"))?,
                    data: data.ok_or_else(|| A::Error::missing_field("data"))?,
                    id: id.ok_or_else(|| A::Error::missing_field("id"))?,
                    retry: retry.flatten(),
                })
            }
        }

        deserializer.deserialize_struct("Event", &["event", "data", "id", "retry"], Vis)
    }
}

/// Event with mutable fields
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EventMut {
    pub event: StrMut,
    pub data: StrMut,
    pub id: StrMut,
    pub retry: Option<Duration>,
}

impl EventMut {
    /// Converts [EventMut] into [Event] by [freezing](StrMut::freeze) the [StrMut] fields
    pub fn freeze(self) -> Event {
        let Self {
            event,
            data,
            id,
            retry,
        } = self;
        Event {
            event: event.freeze(),
            data: data.freeze(),
            id: id.freeze(),
            retry,
        }
    }
}

#[cfg(test)]
#[cfg(feature = "serde")]
mod tests {
    use super::*;

    fn events() -> Vec<Event> {
        let event = |data: &str, retry| Event {
            event: Str::from("message"),
            data: Str::from(data),
            id: Str::from("1"),
            retry,
        };

        vec![
            event("hello", None),
            event("hello", Some(Duration::new(3, 4))),
            event("", None),
            event("quotes \" newlines \n and ünïcödé 🦀", None),
            // ciborium reads through a 4096 byte scratch buffer, so make sure we can go past it
            event(&"é".repeat(5000), None),
        ]
    }

    #[track_caller]
    fn assert_round_trips<E, E2>(
        serialize: impl Fn(&Event) -> Result<Vec<u8>, E>,
        deserialize: impl Fn(&[u8]) -> Result<Event, E2>,
    ) where
        E: core::fmt::Debug,
        E2: core::fmt::Debug,
    {
        for event in events() {
            let bytes = serialize(&event).unwrap();
            assert_eq!(deserialize(&bytes).unwrap(), event);
        }
    }

    #[test]
    fn round_trip_json() {
        assert_round_trips(serde_json::to_vec, |b| serde_json::from_slice(b));
    }

    #[test]
    fn round_trip_json_reader() {
        assert_round_trips(serde_json::to_vec, |b| serde_json::from_reader(b));
    }

    #[test]
    fn round_trip_json_value() {
        for event in events() {
            let value = serde_json::to_value(&event).unwrap();
            assert_eq!(serde_json::from_value::<Event>(value).unwrap(), event);
        }
    }

    #[test]
    fn round_trip_cbor() {
        assert_round_trips(
            |event| {
                let mut buf = Vec::new();
                ciborium::into_writer(event, &mut buf).map(|()| buf)
            },
            |b| ciborium::from_reader(b),
        );
    }

    #[test]
    fn round_trip_postcard() {
        assert_round_trips(postcard::to_allocvec, |b| postcard::from_bytes(b));
    }

    // structs as arrays
    #[test]
    fn round_trip_messagepack_compact() {
        assert_round_trips(rmp_serde::to_vec, |b| rmp_serde::from_slice(b));
    }

    // structs as maps
    #[test]
    fn round_trip_messagepack_named() {
        assert_round_trips(rmp_serde::to_vec_named, |b| rmp_serde::from_slice(b));
    }

    #[test]
    fn json_accepted_shapes() {
        let expected = Event {
            event: Str::from("e"),
            data: Str::from("d"),
            id: Str::from("i"),
            retry: None,
        };

        for json in [
            r#"{"event":"e","data":"d","id":"i"}"#,
            r#"{"event":"e","data":"d","id":"i","retry":null}"#,
            r#"{"id":"i","unknown":{"a":[1]},"data":"d","event":"e"}"#,
            r#"{"event":"e","data":"d","id":"i","escaped\tunknown":1}"#,
            r#"["e","d","i",null]"#,
            r#"["e","d","i"]"#,
        ] {
            assert_eq!(
                serde_json::from_str::<Event>(json).unwrap(),
                expected,
                "{json}"
            );
        }
    }

    #[test]
    fn json_rejected_shapes() {
        for json in [
            r#"{"data":"d","id":"i"}"#,
            r#"{"event":"e","data":"d","data":"d","id":"i"}"#,
            r#"["e","d"]"#,
            "5",
        ] {
            assert!(serde_json::from_str::<Event>(json).is_err(), "{json}");
        }
    }
}
