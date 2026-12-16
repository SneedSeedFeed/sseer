pub mod immutable; // awful name just to avoid overlap
pub mod mutable;
#[cfg(feature = "serde")]
pub mod serde;
pub(crate) mod shared;

pub use immutable::Str;
pub use mutable::StrMut;
