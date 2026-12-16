pub mod immutable; // awful name just to avoid overlap
pub mod mutable;
pub(crate) mod shared;

pub use immutable::Str;
pub use mutable::StrMut;
