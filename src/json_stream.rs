use crate::{
    event::Event,
    str::{Str, shared::impl_generic_as_ref},
};

use core::{
    borrow::Borrow,
    cell::Cell,
    error::Error,
    fmt::Display,
    marker::PhantomData,
    ops::Deref,
    pin::Pin,
    task::{Context, Poll},
};
use futures_core::Stream;
use serde_core::{
    Deserialize, Deserializer, Serialize,
    de::{DeserializeOwned, Error as DeError, Visitor},
};

pin_project_lite::pin_project! {
    #[derive(Debug)]
    pub struct JsonStream<T,S, DeserError = serde_json::Error> {
        #[pin]
        stream_state: JsonStreamState<S>,
        output_marker: PhantomData<fn() -> (T, DeserError)>,
    }
}

pub type DefaultJsonStream<T, S> = JsonStream<T, S, serde_json::Error>;

pub type PathErrorJsonStream<T, S> =
    JsonStream<T, S, serde_path_to_error::Error<serde_json::Error>>;

impl<T, S, DeserError> JsonStream<T, S, DeserError> {
    #[must_use]
    /// Creates a new [`JsonStream`] atop `stream` that returns type T or an error with path information via [serde_path_to_error]
    pub fn new_path(stream: S) -> PathErrorJsonStream<T, S> {
        JsonStream {
            stream_state: JsonStreamState::Active { stream },
            output_marker: PhantomData::<fn() -> (T, serde_path_to_error::Error<serde_json::Error>)>,
        }
    }

    #[must_use]
    /// Creates a new [`JsonStream`] atop `stream` that returns type T or an error
    pub fn new_default(stream: S) -> DefaultJsonStream<T, S>
    where
        T: DeserializeOwned,
    {
        JsonStream {
            stream_state: JsonStreamState::Active { stream },
            output_marker: PhantomData,
        }
    }
}

pin_project_lite::pin_project! {

    #[derive(Debug)]
    #[project = JsonStreamStateProjection]
    enum JsonStreamState<S> {
        Active {
            #[pin]
            stream: S
        },
        Inactive,
    }
}

#[derive(Debug)]
pub enum JsonStreamError<E, E2> {
    Stream(E),
    Deserialize(E2),
}

impl<E, E2> Display for JsonStreamError<E, E2>
where
    E: Display,
    E2: Display,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JsonStreamError::Stream(e) => e.fmt(f),
            JsonStreamError::Deserialize(e2) => e2.fmt(f),
        }
    }
}

impl<E, E2> Error for JsonStreamError<E, E2>
where
    E: Error,
    E2: Error,
{
}

impl<T, S, E> Stream for JsonStream<T, S, serde_json::Error>
where
    S: Stream<Item = Result<Event, E>>,
    T: DeserializeOwned,
{
    type Item = Result<T, JsonStreamError<E, serde_json::Error>>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let mut this = self.project();
        let stream = match this.stream_state.as_mut().project() {
            JsonStreamStateProjection::Active { stream } => stream,
            JsonStreamStateProjection::Inactive => return Poll::Ready(None),
        };

        let Some(next) = core::task::ready!(stream.poll_next(cx)) else {
            this.stream_state.set(JsonStreamState::Inactive);
            return Poll::Ready(None);
        };
        Poll::Ready(Some(next.map_err(JsonStreamError::Stream).and_then(|o| {
            from_str(&o.data).map_err(JsonStreamError::Deserialize)
        })))
    }
}

impl<T, S, E> Stream for JsonStream<T, S, serde_path_to_error::Error<serde_json::Error>>
where
    S: Stream<Item = Result<Event, E>>,
    T: DeserializeOwned,
{
    type Item = Result<T, JsonStreamError<E, serde_path_to_error::Error<serde_json::Error>>>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let mut this = self.project();
        let stream = match this.stream_state.as_mut().project() {
            JsonStreamStateProjection::Active { stream } => stream,
            JsonStreamStateProjection::Inactive => return Poll::Ready(None),
        };

        let Some(next) = core::task::ready!(stream.poll_next(cx)) else {
            this.stream_state.set(JsonStreamState::Inactive);
            return Poll::Ready(None);
        };
        match next {
            Ok(o) => {
                let mut deserializer = serde_json::Deserializer::from_str(&o.data);
                Poll::Ready(Some(
                    with_backing(&o.data, || {
                        serde_path_to_error::deserialize(&mut deserializer)
                    })
                    .and_then(|value| {
                        deserializer.end().map_err(|e| {
                            let root = serde_path_to_error::Track::new().path();
                            serde_path_to_error::Error::new(root, e)
                        })?;
                        Ok(value)
                    })
                    .map_err(JsonStreamError::Deserialize),
                ))
            }
            Err(e) => Poll::Ready(Some(Err(JsonStreamError::Stream(e)))),
        }
    }
}

thread_local! {
    /// The [`Str`] being deserialized on this thread, null if there isn't one. Only set by [`with_backing`]
    static CURRENT_BACKING: Cell<*const Str> = const { Cell::new(core::ptr::null()) }
}

/// A [`Str`] that deserializes without copying when read through a [`JsonStream`] or [`from_str`], by sharing the
/// allocation of the event it came from.
///
/// This is opt-in because **a `JsonStr` keeps the whole chunk its event arrived in alive**, however short the string is.
/// It's a good fit for values you use and drop. For values you hold on to you may wish to
/// use [`String`], [`Str`], or call [`Str::detach`] on the inner value.
///
/// It swaps an allocation for a reference count, so whether it's faster depends on your allocator. With a slow one (such
/// as the Windows default) it usually is, with a fast one (such as mimalloc) only strings of several KiB benefit and
/// short ones are slightly slower than [`String`]. Your mileage may vary, this was tested on a very modern PC with
/// fast RAM so if this does better/worse on older machines I don't know.
///
/// Strings containing escapes (such as `\n` or `\"`) have to be unescaped so are always copied, as is everything
/// deserialized by other means, including [`serde_json::from_str`].
///
/// ```
/// # use futures::{StreamExt, executor::block_on, stream};
/// # use sseer::{EventStream, json_stream::{JsonStr, JsonStream}, str::Str};
/// #[derive(serde::Deserialize)]
/// struct Delta {
///     text: JsonStr,
/// }
///
/// # block_on(async {
/// let chunks = stream::iter([Ok::<_, ()>("data: {\"text\":\"hello\"}\n\n")]);
/// let mut stream = JsonStream::<Delta, _>::new_default(EventStream::new(chunks));
///
/// let delta = stream.next().await.unwrap().unwrap();
/// assert_eq!(delta.text, "hello");
///
/// // copied into its own allocation, so safe to keep around
/// let keep: Str = delta.text.0.detach();
/// # });
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct JsonStr(pub Str);

impl core::fmt::Display for JsonStr {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl Deref for JsonStr {
    type Target = str; // str deref is probably more useful than Str

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for JsonStr {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl AsRef<Str> for JsonStr {
    fn as_ref(&self) -> &Str {
        &self.0
    }
}

impl Borrow<str> for JsonStr {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<Str> for JsonStr {
    fn from(value: Str) -> Self {
        JsonStr(value)
    }
}

impl From<JsonStr> for Str {
    fn from(value: JsonStr) -> Self {
        value.0
    }
}

impl From<JsonStr> for String {
    fn from(value: JsonStr) -> Self {
        value.0.into()
    }
}

impl_generic_as_ref!(JsonStr, str => [&str, str, String, Str]);

impl Serialize for JsonStr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde_core::Serializer,
    {
        serializer.serialize_str(self)
    }
}

/// [`serde_json::from_str`] but any [`JsonStr`] in `T` shares the allocation of `json` rather than copying.
/// Use this to deserialize the data of an [`Event`] without going through a [`JsonStream`].
///
/// ```
/// # use sseer::{json_stream::{self, JsonStr}, str::Str};
/// #[derive(serde::Deserialize)]
/// struct Delta {
///     text: JsonStr,
/// }
///
/// let data = Str::from_static(r#"{"text":"hello"}"#);
/// let delta: Delta = json_stream::from_str(&data)?;
/// assert_eq!(delta.text, "hello");
/// # Ok::<_, serde_json::Error>(())
/// ```
pub fn from_str<'a, T>(json: &'a Str) -> Result<T, serde_json::Error>
where
    T: Deserialize<'a>,
{
    with_backing(json, || serde_json::from_str(json))
}

/// Runs `f` with `b` as the [`Str`] that any [`JsonStr`] may slice from, restoring the previous one afterwards
fn with_backing<T>(b: &Str, f: impl FnOnce() -> T) -> T {
    struct Guard(*const Str);
    impl Drop for Guard {
        fn drop(&mut self) {
            CURRENT_BACKING.set(self.0)
        }
    }

    let _guard = Guard(CURRENT_BACKING.replace(b));
    f()
}

impl<'de> Deserialize<'de> for JsonStr {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct Vis;
        impl<'de> Visitor<'de> for Vis {
            type Value = JsonStr;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a string")
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
            where
                E: DeError,
            {
                // SAFETY: the pointer is either null or was set by `with_backing`, which borrows the `Str` for as long as it is set
                let backing = unsafe { CURRENT_BACKING.get().as_ref() };
                // `v` can come from elsewhere, e.g. a `Deserialize` impl that itself calls `serde_json::from_str`
                let shared = backing.and_then(|backing| backing.try_slice_ref(v));
                Ok(JsonStr(shared.unwrap_or_else(|| Str::copy_from_str(v))))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: DeError,
            {
                Ok(JsonStr(Str::copy_from_str(v)))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: DeError,
            {
                Ok(JsonStr(Str::from(v)))
            }
        }
        deserializer.deserialize_string(Vis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::{StreamExt, executor::block_on, stream};
    use std::{
        collections::HashMap,
        hash::{BuildHasher, RandomState},
        panic::{AssertUnwindSafe, catch_unwind},
    };

    fn event(data: &Str) -> Event {
        Event {
            event: Str::new(),
            data: data.clone(),
            id: Str::new(),
            retry: None,
        }
    }

    /// Deserializes `json` via both kinds of [`JsonStream`], checking they agree
    fn deserialize<T: DeserializeOwned + PartialEq + core::fmt::Debug>(json: &Str) -> T {
        let events = || stream::iter([Ok::<_, ()>(event(json))]);
        let default = block_on(JsonStream::<T, _>::new_default(events()).next());
        let path = block_on(JsonStream::<T, _>::new_path(events()).next());
        let value = default.unwrap().unwrap();
        assert_eq!(value, path.unwrap().unwrap());
        value
    }

    fn is_shared(backing: &Str, s: &str) -> bool {
        backing.as_bytes().as_ptr_range().contains(&s.as_ptr())
    }

    #[test]
    fn shares_unless_escaped() {
        let json = Str::from(String::from(r#"["plain 👍","esc\naped",""]"#));
        let [plain, escaped, empty] = deserialize::<[JsonStr; 3]>(&json);
        assert!(is_shared(&json, &plain));
        assert!(!is_shared(&json, &escaped));

        // outlives everything it was sliced from
        drop(json);
        assert_eq!(plain, "plain 👍");
        assert_eq!(escaped, "esc\naped");
        assert_eq!(empty, "");
    }

    #[test]
    fn shares_through_buffering_enums_and_map_keys() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        #[serde(tag = "type")]
        enum Tagged {
            A { text: JsonStr },
        }
        #[derive(Debug, PartialEq, serde::Deserialize)]
        #[serde(untagged)]
        enum Untagged {
            A { text: JsonStr },
        }

        let json = Str::from(String::from(r#"{"type":"A","text":"hello"}"#));
        let Tagged::A { text } = deserialize(&json);
        assert!(is_shared(&json, &text));
        let Untagged::A { text } = deserialize(&json);
        assert!(is_shared(&json, &text));

        let map: HashMap<JsonStr, JsonStr> = deserialize(&json);
        let (key, value) = map.get_key_value("text").unwrap();
        assert!(is_shared(&json, key) && is_shared(&json, value));
    }

    #[test]
    fn from_str_shares_and_borrows() {
        let json = Str::from(String::from(r#"["shared","borrowed"]"#));
        let (shared, borrowed): (JsonStr, &str) = from_str(&json).unwrap();
        assert_eq!((&*shared, borrowed), ("shared", "borrowed"));
        assert!(is_shared(&json, &shared) && is_shared(&json, borrowed));

        assert!(from_str::<JsonStr>(&Str::from(r#""trailing" 1"#)).is_err());
        assert!(CURRENT_BACKING.get().is_null());
    }

    #[test]
    fn copies_with_plain_serde_json() {
        let json = Str::from(String::from(r#""hello""#));
        let s: JsonStr = serde_json::from_str(&json).unwrap();
        assert_eq!(s, "hello");
        assert!(!is_shared(&json, &s));
    }

    #[test]
    fn copies_from_nested_documents() {
        /// JSON inside of a JSON string
        #[derive(Debug, PartialEq)]
        struct Nested(JsonStr);

        impl<'de> Deserialize<'de> for Nested {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let inner = <String as Deserialize>::deserialize(deserializer)?;
                serde_json::from_str(&inner)
                    .map(Nested)
                    .map_err(D::Error::custom)
            }
        }

        let json = Str::from(String::from(r#"["\"inner\"","outer"]"#));
        let (Nested(inner), outer) = deserialize::<(Nested, JsonStr)>(&json);
        assert_eq!(inner, "inner");
        assert!(!is_shared(&json, &inner));
        assert!(is_shared(&json, &outer));
    }

    #[test]
    fn backing_is_restored() {
        let (a, b) = (Str::from_static("a"), Str::from_static("b"));
        with_backing(&a, || {
            let panicked = catch_unwind(AssertUnwindSafe(|| with_backing(&b, || panic!("oh no"))));
            assert!(panicked.is_err());
            assert!(core::ptr::eq(CURRENT_BACKING.get(), &a));
        });
        assert!(CURRENT_BACKING.get().is_null());
    }

    #[test]
    fn behaves_like_str() {
        let s = JsonStr::from(Str::from("a\"b"));
        let state = RandomState::new();
        assert_eq!(state.hash_one(&s), state.hash_one("a\"b"));
        assert_eq!(s.to_string(), "a\"b");
        assert_eq!(serde_json::to_string(&s).unwrap(), r#""a\"b""#);
        assert_eq!("a\"b", s);
        assert_eq!(Str::from(s.clone()), s);
        assert_eq!(String::from(s), "a\"b");
    }
}
