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
        use serde_core::ser::SerializeMap;

        let mut map = serializer.serialize_map(Some(if self.retry.is_some() { 4 } else { 3 }))?;
        map.serialize_entry("event", &self.event)?;
        map.serialize_entry("data", &self.data)?;
        map.serialize_entry("id", &self.id)?;
        if let Some(retry) = &self.retry {
            map.serialize_entry("retry", retry)?
        }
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
                formatter.write_str(
                    "a map containing the keys: `event`, `data`, `id` and optionally `retry`",
                )
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde_core::de::MapAccess<'de>,
            {
                use serde_core::de::Error;
                let mut event: Option<Str> = None;
                let mut data: Option<Str> = None;
                let mut id: Option<Str> = None;
                let mut retry: Option<Duration> = None;

                while let Some(key) = map.next_key::<&str>()? {
                    match key {
                        "event" => event = Some(map.next_value()?),
                        "data" => data = Some(map.next_value()?),
                        "id" => id = Some(map.next_value()?),
                        "retry" => retry = Some(map.next_value()?),
                        _ => {
                            map.next_value::<serde_core::de::IgnoredAny>()?;
                        }
                    }
                }

                Ok(Event {
                    event: event.ok_or_else(|| A::Error::missing_field("event"))?,
                    data: data.ok_or_else(|| A::Error::missing_field("data"))?,
                    id: id.ok_or_else(|| A::Error::missing_field("id"))?,
                    retry,
                })
            }
        }
        deserializer.deserialize_map(Vis)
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
