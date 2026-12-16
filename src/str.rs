//! UTF-8 string types backed by [`bytes`], [`Str`] and [`StrMut`] are to [`str`](prim@str) what
//! [`Bytes`][bytes::Bytes] and [`BytesMut`][bytes::BytesMut] are to `[u8]`.

pub mod immutable; // awful name just to avoid overlap
pub mod mutable;
#[cfg(feature = "serde")]
mod serde;
pub(crate) mod shared;

pub use immutable::Str;
pub use mutable::StrMut;
