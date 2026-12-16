use crate::event::Event;
use bytes::Bytes;
use bytes_utils::Str;
use core::{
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
            with_backing(&o.data, || serde_json::from_str(&o.data))
                .map_err(JsonStreamError::Deserialize)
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

thread_local! { static CURRENT_BACKING: Cell<*const Str> = const { Cell::new(core::ptr::null()) } }

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct JsonStr(pub Str);

impl core::fmt::Display for JsonStr {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl Deref for JsonStr {
    type Target = str; // str deref is probably more useful than bytes_utils::Str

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

impl Serialize for JsonStr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde_core::Serializer,
    {
        self.0.serialize(serializer)
    }
}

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

// bytes_utils implements From<&str> via its FromIterator impl using an iter::once which just smells funny to me
fn copy_str(s: &str) -> Str {
    let bytes = Bytes::copy_from_slice(s.as_bytes());
    // SAFETY: bytes is guaranteed to be utf-8 because it just came from an &str which was also utf-8
    unsafe { Str::from_inner_unchecked(bytes) }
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
                let ptr = CURRENT_BACKING.get();
                if !ptr.is_null() {
                    // SAFETY: ptr is not null, and we guarantee that said ptr is aimed at a valid `Str` still on this thread's stack
                    let backing = unsafe { &*ptr };

                    let in_range = {
                        let backing_range = backing.as_bytes().as_ptr_range();
                        let val_range = v.as_bytes().as_ptr_range();
                        val_range.start >= backing_range.start && val_range.end <= backing_range.end
                    };

                    if in_range {
                        Ok(JsonStr(backing.slice_ref(v)))
                    } else {
                        Ok(JsonStr(copy_str(v)))
                    }
                } else {
                    Ok(JsonStr(copy_str(v)))
                }
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: DeError,
            {
                Ok(JsonStr(copy_str(v)))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: DeError,
            {
                // i have checked, the bytes_utils impl of From<String> basically does <Bytes as From<Vec<u8>>>
                Ok(JsonStr(Str::from(v)))
            }
        }
        deserializer.deserialize_string(Vis)
    }
}
