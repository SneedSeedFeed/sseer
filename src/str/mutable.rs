extern crate alloc;

use alloc::{borrow::Cow, boxed::Box, rc::Rc, string::String, sync::Arc, vec::Vec};
use core::{
    borrow::{Borrow, BorrowMut},
    convert::Infallible,
    hash::Hash,
    ops::{Add, AddAssign, Deref, DerefMut, Index, IndexMut},
    str::{FromStr, Utf8Error},
};

use bytes::{Bytes, BytesMut};

use crate::str::{immutable::Str, shared::impl_generic_as_ref};

/// Growable mutable string, a UTF-8 wrapper around [`BytesMut`]. [Freezes](StrMut::freeze) into a [`Str`].
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct StrMut(pub(super) BytesMut);

impl StrMut {
    /// Creates an empty [`StrMut`].
    pub fn new() -> StrMut {
        StrMut(BytesMut::new())
    }

    /// Creates an empty [`StrMut`] with space for at least `capacity` bytes.
    pub fn with_capacity(capacity: usize) -> StrMut {
        StrMut(BytesMut::with_capacity(capacity))
    }

    /// Wraps `bytes` without checking they are valid UTF-8.
    ///
    /// # Safety
    /// `bytes` must be valid UTF-8.
    pub const unsafe fn from_utf8_unchecked(bytes: BytesMut) -> StrMut {
        StrMut(bytes)
    }

    /// Wraps `bytes` without copying if they are valid UTF-8.
    pub fn from_utf8(bytes: BytesMut) -> Result<StrMut, Utf8Error> {
        match str::from_utf8(&bytes) {
            // SAFETY: We just checked the bytes are valid UTF-8
            Ok(_) => Ok(unsafe { StrMut::from_utf8_unchecked(bytes) }),
            Err(e) => Err(e),
        }
    }

    /// Copies `str` into a new allocation.
    pub fn copy_from_str(str: &str) -> StrMut {
        // SAFETY: bytes are copied from a str
        unsafe { StrMut::from_utf8_unchecked(BytesMut::from(str)) }
    }

    /// Copies `slice` into a new allocation if it is valid UTF-8.
    pub fn copy_from_slice(slice: &[u8]) -> Result<StrMut, Utf8Error> {
        str::from_utf8(slice).map(StrMut::copy_from_str)
    }

    /// Unwraps into the underlying [`BytesMut`].
    pub fn into_inner(self) -> BytesMut {
        self.0
    }

    /// Borrows the underlying [`BytesMut`].
    pub const fn as_inner(&self) -> &BytesMut {
        &self.0
    }

    /// Mutably borrows the underlying [`BytesMut`].
    ///
    /// # Safety
    /// The contents must be valid UTF-8 when the borrow ends.
    pub const unsafe fn as_inner_mut(&mut self) -> &mut BytesMut {
        &mut self.0
    }

    /// Borrows the contents as a `&str`.
    pub fn as_str(&self) -> &str {
        self.deref()
    }

    /// Borrows the contents as a `&mut str`.
    pub fn as_mut_str(&mut self) -> &mut str {
        self.deref_mut()
    }

    /// Returns the number of bytes the string can hold without reallocating.
    pub fn capacity(&self) -> usize {
        self.0.capacity()
    }

    /// Reserves capacity for at least `additional` more bytes, see [`BytesMut::reserve`].
    pub fn reserve(&mut self, additional: usize) {
        self.0.reserve(additional);
    }

    /// Like [`StrMut::reserve`] but never allocates, returns `false` if there isn't enough capacity. See
    /// [`BytesMut::try_reclaim`].
    #[must_use = "the capacity is not guaranteed unless this returns true"]
    pub fn try_reclaim(&mut self, additional: usize) -> bool {
        self.0.try_reclaim(additional)
    }

    /// Takes the contents, leaving `self` empty with any spare capacity. This is [`BytesMut::split`], renamed to avoid
    /// shadowing [`str::split`].
    #[must_use = "consider `clear` if you don't need the contents"]
    pub fn split_built(&mut self) -> StrMut {
        StrMut(self.0.split())
    }

    /// Appends `other`, in O(1) if the two were previously [split](StrMut::split_off) from each other. See
    /// [`BytesMut::unsplit`].
    pub fn unsplit(&mut self, other: StrMut) {
        self.0.unsplit(other.0);
    }

    /// Appends `str`.
    pub fn push_str(&mut self, str: &str) {
        self.0.extend_from_slice(str.as_bytes());
    }

    /// Appends `char`.
    pub fn push(&mut self, char: char) {
        self.push_str(char.encode_utf8(&mut [0u8; 4]));
    }

    /// Converts into an immutable [`Str`] without copying.
    pub fn freeze(self) -> Str {
        // SAFETY: StrMut is guaranteed to always contain valid UTF-8
        unsafe { Str::from_utf8_unchecked(self.into_inner().freeze()) }
    }
}

impl core::fmt::Debug for StrMut {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.deref().fmt(f)
    }
}

impl core::fmt::Display for StrMut {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.deref().fmt(f)
    }
}

impl core::fmt::Write for StrMut {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        self.push_str(s);
        Ok(())
    }

    fn write_char(&mut self, c: char) -> core::fmt::Result {
        self.push(c);
        Ok(())
    }
}

impl Deref for StrMut {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        // SAFETY: StrMut is guaranteed to always contain valid UTF-8
        unsafe { str::from_utf8_unchecked(&self.0) }
    }
}

impl DerefMut for StrMut {
    fn deref_mut(&mut self) -> &mut Self::Target {
        // SAFETY: StrMut is guaranteed to always contain valid UTF-8, and &mut str can't be used to safely break that
        unsafe { str::from_utf8_unchecked_mut(&mut self.0) }
    }
}

impl AsRef<str> for StrMut {
    fn as_ref(&self) -> &str {
        self.deref()
    }
}

impl AsRef<[u8]> for StrMut {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl AsRef<BytesMut> for StrMut {
    fn as_ref(&self) -> &BytesMut {
        &self.0
    }
}

#[cfg(feature = "std")]
impl AsRef<std::path::Path> for StrMut {
    fn as_ref(&self) -> &std::path::Path {
        self.deref().as_ref()
    }
}

#[cfg(feature = "std")]
impl AsRef<std::ffi::OsStr> for StrMut {
    fn as_ref(&self) -> &std::ffi::OsStr {
        self.deref().as_ref()
    }
}

impl AsMut<str> for StrMut {
    fn as_mut(&mut self) -> &mut str {
        self.deref_mut()
    }
}

impl Borrow<str> for StrMut {
    fn borrow(&self) -> &str {
        self.deref()
    }
}

impl BorrowMut<str> for StrMut {
    fn borrow_mut(&mut self) -> &mut str {
        self.deref_mut()
    }
}

impl Hash for StrMut {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.deref().hash(state);
    }
}

impl<I> Index<I> for StrMut
where
    str: Index<I>,
{
    type Output = <str as Index<I>>::Output;

    fn index(&self, index: I) -> &Self::Output {
        self.deref().index(index)
    }
}

impl<I> IndexMut<I> for StrMut
where
    str: IndexMut<I>,
{
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        self.deref_mut().index_mut(index)
    }
}

impl Add<&str> for StrMut {
    type Output = StrMut;

    fn add(mut self, rhs: &str) -> Self::Output {
        self.push_str(rhs);
        self
    }
}

impl AddAssign<&str> for StrMut {
    fn add_assign(&mut self, rhs: &str) {
        self.push_str(rhs);
    }
}

// unlike `Str` there is no static representation to preserve, so this takes any lifetime and copies
impl From<&str> for StrMut {
    fn from(value: &str) -> Self {
        StrMut::copy_from_str(value)
    }
}

impl From<&String> for StrMut {
    fn from(value: &String) -> Self {
        StrMut::copy_from_str(value)
    }
}

impl From<char> for StrMut {
    fn from(value: char) -> Self {
        StrMut::copy_from_str(value.encode_utf8(&mut [0u8; 4]))
    }
}

impl From<Str> for StrMut {
    fn from(value: Str) -> Self {
        // SAFETY: Str is guaranteed to always contain valid UTF-8
        unsafe { StrMut::from_utf8_unchecked(BytesMut::from(value.into_inner())) }
    }
}

impl From<String> for StrMut {
    fn from(value: String) -> Self {
        Str::from(value).into()
    }
}

impl From<Box<str>> for StrMut {
    fn from(value: Box<str>) -> Self {
        Str::from(value).into()
    }
}

impl From<Cow<'_, str>> for StrMut {
    fn from(value: Cow<'_, str>) -> Self {
        match value {
            Cow::Borrowed(s) => Self::copy_from_str(s),
            Cow::Owned(s) => Self::from(s),
        }
    }
}

impl From<StrMut> for BytesMut {
    fn from(value: StrMut) -> Self {
        value.into_inner()
    }
}

impl From<StrMut> for Bytes {
    fn from(value: StrMut) -> Self {
        value.into_inner().freeze()
    }
}

impl From<StrMut> for Vec<u8> {
    fn from(value: StrMut) -> Self {
        value.into_inner().into()
    }
}

impl From<StrMut> for String {
    fn from(value: StrMut) -> Self {
        // SAFETY: StrMut is guaranteed to always contain valid UTF-8
        unsafe { String::from_utf8_unchecked(value.into()) }
    }
}

impl From<StrMut> for Box<str> {
    fn from(value: StrMut) -> Self {
        String::from(value).into_boxed_str()
    }
}

impl From<StrMut> for Box<[u8]> {
    fn from(value: StrMut) -> Self {
        Vec::<u8>::from(value).into_boxed_slice()
    }
}

impl From<StrMut> for Cow<'_, str> {
    fn from(value: StrMut) -> Self {
        Cow::Owned(value.into())
    }
}

impl FromStr for StrMut {
    type Err = Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::copy_from_str(s))
    }
}

impl TryFrom<BytesMut> for StrMut {
    type Error = Utf8Error;

    fn try_from(value: BytesMut) -> Result<Self, Self::Error> {
        StrMut::from_utf8(value)
    }
}

impl TryFrom<&[u8]> for StrMut {
    type Error = Utf8Error;

    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        StrMut::copy_from_slice(value)
    }
}

macro_rules! impl_try_from_via_str {
    ([$($ty:ty),*]) => {
        $(
            impl TryFrom<$ty> for StrMut {
                type Error = Utf8Error;

                fn try_from(value: $ty) -> Result<Self, Self::Error> {
                    Str::try_from(value).map(StrMut::from)
                }
            }
        )*
    };
}

impl_try_from_via_str!([Bytes, Vec<u8>, Box<[u8]>]);

impl<T> FromIterator<T> for StrMut
where
    String: FromIterator<T>,
{
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        String::from_iter(iter).into()
    }
}

impl Extend<char> for StrMut {
    fn extend<I: IntoIterator<Item = char>>(&mut self, iter: I) {
        let iter = iter.into_iter();
        self.0.reserve(iter.size_hint().0);
        iter.for_each(|c| self.push(c));
    }
}

impl<'a> Extend<&'a char> for StrMut {
    fn extend<I: IntoIterator<Item = &'a char>>(&mut self, iter: I) {
        self.extend(iter.into_iter().copied());
    }
}

macro_rules! impl_extend_str {
    ([$($ty:ty),*]) => {
        $(
            impl Extend<$ty> for StrMut {
                fn extend<I: IntoIterator<Item = $ty>>(&mut self, iter: I) {
                    iter.into_iter().for_each(|s| self.push_str(&s));
                }
            }
        )*
    };
    ('a [$($ty:ty),*]) => {
        $(
            impl<'a> Extend<$ty> for StrMut {
                fn extend<I: IntoIterator<Item = $ty>>(&mut self, iter: I) {
                    iter.into_iter().for_each(|s| self.push_str(&s));
                }
            }
        )*
    }
}

impl_extend_str!([String, Box<str>, Str]);
impl_extend_str!('a [&'a String, &'a str, &'a Str]);

impl<'a> Extend<Cow<'a, str>> for StrMut {
    fn extend<I: IntoIterator<Item = Cow<'a, str>>>(&mut self, iter: I) {
        iter.into_iter().for_each(|s| self.push_str(&s));
    }
}

impl_generic_as_ref!(StrMut, str => [&str, str, String, Box<str>, Arc<str>, Rc<str>, &mut str, Cow<'_, str>]);
impl_generic_as_ref!(StrMut, [u8] => [&[u8], [u8], Vec<u8>, Box<[u8]>, Bytes, BytesMut, Arc<[u8]>, Rc<[u8]>, &mut [u8], Cow<'_, [u8]>]);

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use core::fmt::Write;
    use std::{
        collections::HashMap,
        format,
        hash::{BuildHasher, RandomState},
    };

    #[test]
    fn hash_matches_str() {
        let state = RandomState::new();
        assert_eq!(
            state.hash_one(StrMut::from("👍 hi")),
            state.hash_one("👍 hi")
        );

        let map = HashMap::from([(StrMut::from("key"), 1)]);
        assert_eq!(map.get("key"), Some(&1));
    }

    #[test]
    fn owned_conversions_reuse_the_allocation() {
        // both with and without spare capacity, since `Bytes` represents them differently
        for spare in [0, 16] {
            let mut string = String::with_capacity(5 + spare);
            string.push_str("hello");
            let ptr = string.as_ptr();

            let str_mut = StrMut::from(string);
            assert_eq!(str_mut, "hello");
            assert_eq!(str_mut.as_ptr(), ptr);
            assert!(str_mut.as_inner().capacity() >= 5 + spare);

            let str_mut = StrMut::from(str_mut.freeze());
            assert_eq!(str_mut.as_ptr(), ptr);

            let string = String::from(str_mut);
            assert_eq!(string, "hello");
            assert_eq!(string.as_ptr(), ptr);
        }
    }

    #[test]
    fn from_shared_str_copies() {
        let original = Str::from(String::from("hello"));
        let mut copy = StrMut::from(original.clone());
        copy.make_ascii_uppercase();
        assert_eq!(copy, "HELLO");
        assert_eq!(original, "hello");

        let mut copy = StrMut::from(Str::from_static("hello"));
        copy.push('!');
        assert_eq!(copy, "hello!");
    }

    #[test]
    fn rejects_invalid_utf8() {
        const BAD: &[u8] = &[b'a', 0xff];
        assert!(StrMut::from_utf8(BytesMut::from(BAD)).is_err());
        assert!(StrMut::copy_from_slice(BAD).is_err());
        assert!(StrMut::try_from(BAD).is_err());
        assert!(StrMut::try_from(BytesMut::from(BAD)).is_err());
        assert!(StrMut::try_from(Bytes::from_static(BAD)).is_err());
        assert!(StrMut::try_from(BAD.to_vec()).is_err());
        assert!(StrMut::try_from(Box::<[u8]>::from(BAD)).is_err());

        assert_eq!(StrMut::try_from("👍".as_bytes()).unwrap(), "👍");
    }

    #[test]
    fn appending() {
        let mut s = StrMut::new();
        s.push('é');
        s.push_str("👍");
        s += "a";
        write!(s, "{}-{:?}", 1, 'b').unwrap();
        s.extend(['c', 'd']);
        s.extend(&['e']);
        s.extend(["f", "g"]);
        s.extend([String::from("h")]);
        s.extend([Box::<str>::from("i")]);
        s.extend([Cow::Borrowed("j")]);
        s.extend([Str::from_static("k")]);
        assert_eq!(s + "l", "é👍a1-'b'cdefghijkl");

        assert_eq!(StrMut::from_iter(["a", "b"]), "ab");
        assert_eq!(['a', '👍'].iter().collect::<StrMut>(), "a👍");
    }

    #[test]
    fn split_built_keeps_spare_capacity() {
        let mut s = StrMut::with_capacity(16);
        s.push_str("hello");
        let built = s.split_built();
        assert_eq!((&*built, &*s), ("hello", ""));
        assert!(s.capacity() >= 11);
        s.push_str("world");
        assert_eq!((&*built, &*s), ("hello", "world"));
    }

    #[test]
    fn unsplit_rejoins() {
        let mut s = StrMut::from("a👍b");
        let ptr = s.as_ptr();
        let tail = s.split_off(5);
        s.unsplit(tail);
        assert_eq!(s, "a👍b");
        assert_eq!(s.as_ptr(), ptr);

        s.unsplit(StrMut::from("c"));
        assert_eq!(s, "a👍bc");
    }

    #[test]
    fn mutating_in_place() {
        let mut s = StrMut::from("hello");
        s[..1].make_ascii_uppercase();
        assert_eq!(s, "Hello");
        let clone = s.clone();
        s.as_mut_str().make_ascii_uppercase();
        assert_eq!((&*s, &*clone), ("HELLO", "Hello"));
    }

    #[test]
    #[should_panic]
    fn index_mut_checks_char_boundaries() {
        let mut s = StrMut::from("👍");
        s[1..].make_ascii_uppercase();
    }

    #[test]
    fn comparisons() {
        let s = StrMut::from("b");
        let string = String::from("b");
        assert_eq!(s, "b");
        assert_eq!("b", s);
        assert_eq!(s, string);
        assert_eq!(string, s);
        assert_eq!(s, Cow::Borrowed("b"));
        assert_eq!(s, Str::from_static("b"));
        assert_eq!(Str::from_static("b"), s);
        assert_eq!(s, b"b"[..]);
        assert!(s > "a");
        assert!("a" < s);
        assert!(s < Str::from_static("c"));
    }

    #[test]
    fn formatting_matches_str() {
        let s = StrMut::from("a\"\n");
        assert_eq!(
            format!("{s}|{s:?}|{s:>5}"),
            format!("{0}|{0:?}|{0:>5}", "a\"\n")
        );
    }
}
