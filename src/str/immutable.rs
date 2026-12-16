extern crate alloc;

use alloc::{borrow::Cow, boxed::Box, rc::Rc, string::String, sync::Arc, vec::Vec};
use core::{
    borrow::Borrow,
    convert::Infallible,
    hash::Hash,
    ops::{Deref, Index},
    str::{FromStr, Utf8Error},
};

use bytes::{Bytes, BytesMut};

use crate::str::{mutable::StrMut, shared::impl_generic_as_ref};

/// Cheaply cloneable immutable string, a UTF-8 wrapper around [`Bytes`].
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Str(pub(super) Bytes);

impl Str {
    /// Creates an empty [`Str`] without allocating.
    pub const fn new() -> Str {
        Str::from_static("")
    }

    /// Wraps `bytes` without checking they are valid UTF-8.
    ///
    /// # Safety
    /// `bytes` must be valid UTF-8.
    pub const unsafe fn from_utf8_unchecked(bytes: Bytes) -> Str {
        Str(bytes)
    }

    /// Wraps `bytes` without copying if they are valid UTF-8.
    #[inline]
    pub fn from_utf8(bytes: Bytes) -> Result<Str, Utf8Error> {
        match str::from_utf8(&bytes) {
            // SAFETY: We just checked the bytes are valid UTF-8
            Ok(_) => Ok(unsafe { Str::from_utf8_unchecked(bytes) }),
            Err(e) => Err(e),
        }
    }

    /// Wraps the contents of `owner` without copying if they are valid UTF-8, see [`Bytes::from_owner`].
    pub fn try_from_owner<T: AsRef<[u8]> + Send + 'static>(owner: T) -> Result<Str, Utf8Error> {
        let bytes = Bytes::from_owner(owner);
        Str::from_utf8(bytes)
    }

    /// Wraps a static string without allocating.
    pub const fn from_static(str: &'static str) -> Str {
        unsafe { Str::from_utf8_unchecked(Bytes::from_static(str.as_bytes())) }
    }

    /// Copies `str` into a new allocation.
    pub fn copy_from_str(str: &str) -> Str {
        let bytes = Bytes::copy_from_slice(str.as_bytes());
        unsafe { Str::from_utf8_unchecked(bytes) }
    }

    /// Copies `slice` into a new allocation if it is valid UTF-8.
    pub fn copy_from_slice(slice: &[u8]) -> Result<Str, Utf8Error> {
        str::from_utf8(slice).map(Str::copy_from_str)
    }

    /// Unwraps into the underlying [`Bytes`].
    pub fn into_inner(self) -> Bytes {
        self.0
    }

    /// Borrows the underlying [`Bytes`].
    pub const fn as_inner(&self) -> &Bytes {
        &self.0
    }

    /// Borrows the contents as a `&str`.
    pub fn as_str(&self) -> &str {
        self.deref()
    }

    /// Returns `true` if this is the only handle to the data. Always `false` for static or owner-backed strings, see
    /// [`Bytes::is_unique`].
    pub fn is_unique(&self) -> bool {
        self.0.is_unique()
    }

    /// Returns `range` of `self` as a [`Str`] sharing the same allocation.
    ///
    /// O(1), but keeps the entire allocation alive, see [`Str::detach`].
    ///
    /// # Panics
    /// If `range` is out of bounds or not on char boundaries.
    #[track_caller]
    pub fn slice<R>(&self, range: R) -> Str
    where
        str: Index<R, Output = str>,
    {
        self.slice_ref(&self[range])
    }

    /// Turns a `&str` borrowed from `self` into a [`Str`] sharing the same allocation.
    ///
    /// O(1), but keeps the entire allocation alive, see [`Str::detach`].
    ///
    /// ```
    /// # use sseer::str::Str;
    /// let s = Str::from_static("  hello world ");
    /// assert_eq!(s.slice_ref(s.trim()), "hello world");
    ///
    /// let words: Vec<Str> = s.split_whitespace().map(|word| s.slice_ref(word)).collect();
    /// assert_eq!(words, ["hello", "world"]);
    /// ```
    ///
    /// # Panics
    /// If `subset` is non-empty and not contained within `self`.
    #[track_caller]
    pub fn slice_ref(&self, subset: &str) -> Str {
        // SAFETY: the returned bytes are exactly those of `subset`, which is a str
        unsafe { Str::from_utf8_unchecked(self.0.slice_ref(subset.as_bytes())) }
    }

    /// Like [`Str::slice_ref`] but returns `None` instead of panicking if `subset` is not contained within `self`.
    pub fn try_slice_ref(&self, subset: &str) -> Option<Str> {
        if subset.is_empty() {
            return Some(Str::new());
        }

        let outer = self.as_bytes().as_ptr_range();
        let inner = subset.as_bytes().as_ptr_range();
        (outer.start <= inner.start && inner.end <= outer.end).then(|| self.slice_ref(subset))
    }

    /// Converts into a [`StrMut`] without copying if [unique](Str::is_unique), otherwise gives `self` back. Use
    /// [`StrMut::from`] to fall back to copying.
    pub fn try_into_mut(self) -> Result<StrMut, Str> {
        match self.0.try_into_mut() {
            // SAFETY: Str is guaranteed to always contain valid UTF-8
            Ok(bytes) => Ok(unsafe { StrMut::from_utf8_unchecked(bytes) }),
            Err(bytes) => Err(Str(bytes)),
        }
    }

    /// Copies `self` into its own allocation, so it no longer keeps a larger shared one alive.
    pub fn detach(&self) -> Str {
        Str::copy_from_str(self)
    }

    /// Replaces `self` with a [detached](Str::detach) copy.
    pub fn detach_in_place(&mut self) {
        *self = Str::copy_from_str(self)
    }
}

impl core::fmt::Debug for Str {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.deref().fmt(f)
    }
}

impl core::fmt::Display for Str {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.deref().fmt(f)
    }
}

impl Deref for Str {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        // SAFETY: Str is guaranteed to always contain valid UTF-8
        unsafe { str::from_utf8_unchecked(&self.0) }
    }
}

impl AsRef<str> for Str {
    fn as_ref(&self) -> &str {
        self.deref()
    }
}

impl AsRef<[u8]> for Str {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl AsRef<Bytes> for Str {
    fn as_ref(&self) -> &Bytes {
        &self.0
    }
}

#[cfg(feature = "std")]
impl AsRef<std::path::Path> for Str {
    fn as_ref(&self) -> &std::path::Path {
        self.deref().as_ref()
    }
}

#[cfg(feature = "std")]
impl AsRef<std::ffi::OsStr> for Str {
    fn as_ref(&self) -> &std::ffi::OsStr {
        self.deref().as_ref()
    }
}

impl Borrow<str> for Str {
    fn borrow(&self) -> &str {
        self.deref()
    }
}

impl Hash for Str {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.deref().hash(state);
    }
}

impl From<&'static str> for Str {
    fn from(value: &'static str) -> Self {
        Str::from_static(value)
    }
}

impl From<Box<str>> for Str {
    fn from(value: Box<str>) -> Self {
        let utf8_bytes = value.into_boxed_bytes();
        let bytes = Bytes::from(utf8_bytes);

        unsafe { Str::from_utf8_unchecked(bytes) }
    }
}

impl From<StrMut> for Str {
    fn from(value: StrMut) -> Self {
        value.freeze()
    }
}

impl From<Str> for String {
    fn from(value: Str) -> Self {
        let vec = Vec::<u8>::from(value.into_inner());
        unsafe { String::from_utf8_unchecked(vec) }
    }
}

impl From<String> for Str {
    fn from(value: String) -> Self {
        unsafe { Str::from_utf8_unchecked(Bytes::from(value)) }
    }
}

impl From<Str> for Bytes {
    fn from(value: Str) -> Self {
        value.into_inner()
    }
}

impl From<Str> for Box<str> {
    fn from(value: Str) -> Self {
        String::from(value).into_boxed_str()
    }
}

impl From<Str> for Vec<u8> {
    fn from(value: Str) -> Self {
        String::from(value).into_bytes()
    }
}

impl From<Str> for Box<[u8]> {
    fn from(value: Str) -> Self {
        Box::<str>::from(value).into_boxed_bytes()
    }
}

impl From<&String> for Str {
    fn from(value: &String) -> Self {
        Str::copy_from_str(value)
    }
}

impl From<Cow<'static, str>> for Str {
    fn from(value: Cow<'static, str>) -> Self {
        match value {
            Cow::Borrowed(s) => Self::from_static(s),
            Cow::Owned(s) => Self::from(s),
        }
    }
}

impl From<Str> for Cow<'_, str> {
    fn from(value: Str) -> Self {
        Cow::Owned(value.into())
    }
}

impl From<Str> for BytesMut {
    fn from(value: Str) -> Self {
        value.into_inner().into()
    }
}

impl From<char> for Str {
    fn from(value: char) -> Self {
        let mut buf = [0u8; 4];
        let s = value.encode_utf8(&mut buf);
        Str::copy_from_str(s)
    }
}

impl FromStr for Str {
    type Err = Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::copy_from_str(s))
    }
}

impl<T> FromIterator<T> for Str
where
    String: FromIterator<T>,
{
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        String::from_iter(iter).into()
    }
}

impl<'a> FromIterator<&'a Str> for String {
    fn from_iter<I: IntoIterator<Item = &'a Str>>(iter: I) -> Self {
        String::from_iter(iter.into_iter().map(Str::as_str))
    }
}

impl FromIterator<Str> for String {
    fn from_iter<I: IntoIterator<Item = Str>>(iter: I) -> Self {
        let mut out = String::new();
        iter.into_iter().for_each(|s| out.push_str(&s));
        out
    }
}

impl_generic_as_ref!(Str, str => [StrMut, &str, str, String, Box<str>, Arc<str>, Rc<str>, &mut str, Cow<'_, str>]);
impl_generic_as_ref!(Str, [u8] => [&[u8], [u8], Vec<u8>, Box<[u8]>, Bytes, BytesMut, Arc<[u8]>, Rc<[u8]>, &mut [u8], Cow<'_, [u8]>]);

impl TryFrom<Bytes> for Str {
    type Error = Utf8Error;

    fn try_from(value: Bytes) -> Result<Self, Self::Error> {
        Str::from_utf8(value)
    }
}

macro_rules! impl_try_from {
    ([$($ty:ty),*]) => {
        $(
            impl TryFrom<$ty> for Str {
                type Error = Utf8Error;

                fn try_from(value: $ty) -> Result<Self, Self::Error> {
                    match core::str::from_utf8(value.as_ref()) {
                        Ok(_) => Ok(unsafe { Str::from_utf8_unchecked(Bytes::from(value)) }),
                        Err(e) => Err(e)
                    }
                }
            }
        )*
    };
}

impl_try_from!([Vec<u8>, &'static [u8], Box<[u8]>, BytesMut]);

impl<I> Index<I> for Str
where
    str: Index<I>,
{
    type Output = <str as Index<I>>::Output;

    fn index(&self, index: I) -> &Self::Output {
        self.deref().index(index)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::{
        collections::HashMap,
        format,
        hash::{BuildHasher, RandomState},
    };

    #[test]
    fn hash_matches_str() {
        let state = RandomState::new();
        assert_eq!(state.hash_one(Str::from("👍 hi")), state.hash_one("👍 hi"));

        let map = HashMap::from([(Str::from("key"), 1)]);
        assert_eq!(map.get("key"), Some(&1));
    }

    #[test]
    fn slicing_shares_the_allocation() {
        let s = Str::from(String::from("a👍b"));
        let emoji = s.slice(1..5);
        assert_eq!(emoji, "👍");
        assert_eq!(emoji.as_ptr(), s[1..].as_ptr());
        assert_eq!(s.slice(..), s);
        assert_eq!(s.slice(6..), "");
        assert_eq!(s.slice_ref(s.trim_start_matches('a')), "👍b");
        assert_eq!(s.slice_ref(""), "");
    }

    #[test]
    #[should_panic]
    fn slice_checks_char_boundaries() {
        let _ = Str::from("👍").slice(1..);
    }

    #[test]
    #[should_panic]
    fn slice_ref_rejects_foreign_str() {
        let _ = Str::from(String::from("hello")).slice_ref("hello");
    }

    #[test]
    fn try_slice_ref_rejects_foreign_str() {
        let s = Str::from(String::from("a👍b"));
        let inner = s.slice(1..5);
        assert_eq!(s.try_slice_ref(&s).unwrap().as_ptr(), s.as_ptr());
        assert_eq!(s.try_slice_ref(&s[1..5]).unwrap().as_ptr(), inner.as_ptr());
        assert_eq!(s.try_slice_ref("").unwrap(), "");
        assert!(s.try_slice_ref("a👍b").is_none());
        // same allocation, but sticking out of either end of `inner`
        assert!(inner.try_slice_ref(&s[..5]).is_none());
        assert!(inner.try_slice_ref(&s[1..]).is_none());
    }

    #[test]
    fn try_into_mut_only_when_unique() {
        let s = Str::from(String::from("hello"));
        let ptr = s.as_ptr();
        let other = s.clone();
        let s = s.try_into_mut().unwrap_err();
        assert_eq!(s, "hello");
        drop(other);
        assert_eq!(s.try_into_mut().unwrap().as_ptr(), ptr);

        assert!(Str::from_static("hello").try_into_mut().is_err());
    }

    #[test]
    fn formatting_matches_str() {
        let s = Str::from("a\"\n👍");
        assert_eq!(
            format!("{s}|{s:?}|{s:>5}"),
            format!("{0}|{0:?}|{0:>5}", "a\"\n👍")
        );
    }

    #[test]
    fn ordering_matches_str() {
        let strs = ["", "a", "aa", "b", "é", "👍", "\u{ffff}"];
        for a in strs {
            for b in strs {
                let (str_a, str_b) = (Str::from(a), Str::from(b));
                assert_eq!(str_a.cmp(&str_b), a.cmp(b));
                assert_eq!(str_a == str_b, a == b);
            }
        }
    }
}
