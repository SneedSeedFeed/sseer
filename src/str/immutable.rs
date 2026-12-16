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

use crate::str::mutable::StrMut;

pub struct Str(Bytes);

impl Str {
    /// # Safety
    /// Caller must ensure `bytes` contains only valid UTF-8
    pub const unsafe fn from_utf8_unchecked(bytes: Bytes) -> Str {
        Str(bytes)
    }

    pub fn from_utf8(bytes: Bytes) -> Result<Str, Utf8Error> {
        str::from_utf8(&bytes)
            .map(drop)
            .map(|_| unsafe { Str::from_utf8_unchecked(bytes) })
    }

    pub fn try_from_owner<T: AsRef<[u8]> + Send + 'static>(owner: T) -> Result<Str, Utf8Error> {
        let bytes = Bytes::from_owner(owner);
        Str::from_utf8(bytes)
    }

    pub const fn from_static(str: &'static str) -> Str {
        unsafe { Str::from_utf8_unchecked(Bytes::from_static(str.as_bytes())) }
    }

    pub fn copy_from_str(str: &str) -> Str {
        let bytes = Bytes::copy_from_slice(str.as_bytes());
        unsafe { Str::from_utf8_unchecked(bytes) }
    }

    pub fn copy_from_slice(slice: &[u8]) -> Result<Str, Utf8Error> {
        str::from_utf8(slice).map(Str::copy_from_str)
    }

    pub fn into_inner(self) -> Bytes {
        self.0
    }

    pub const fn as_inner(&self) -> &Bytes {
        &self.0
    }

    pub fn as_str(&self) -> &str {
        self.deref()
    }

    pub fn is_unique(&self) -> bool {
        self.0.is_unique()
    }

    /// Create a copy of `Self`
    pub fn detach(&self) -> Str {
        Str::copy_from_str(self)
    }

    /// Replace self with a detached copy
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

impl Clone for Str {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl Default for Str {
    fn default() -> Self {
        Str(Bytes::new())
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

// like having a T: AsRef<R> bound without the orphan rule threatening my life
macro_rules! impl_generic_as_ref {
    ($target:ty => [$($ty:ty),*]) => {
        $(
            impl PartialEq<$ty> for Str {
                fn eq(&self, other: &$ty) -> bool {
                    <Self as AsRef<$target>>::as_ref(self).eq(<$ty as AsRef<$target>>::as_ref(other))
                }
            }

            impl PartialEq<Str> for $ty {
                fn eq(&self, other: &Str) -> bool {
                    <Self as AsRef<$target>>::as_ref(self).eq(<Str as AsRef<$target>>::as_ref(other))
                }
            }

            impl PartialOrd<$ty> for Str {
                fn partial_cmp(&self, rhs: &$ty) -> Option<core::cmp::Ordering> {
                    <Self as AsRef<$target>>::as_ref(self).partial_cmp(<$ty as AsRef<$target>>::as_ref(rhs))
                }
            }

            impl PartialOrd<Str> for $ty {
                fn partial_cmp(&self, rhs: &Str) -> Option<core::cmp::Ordering> {
                    <Self as AsRef<$target>>::as_ref(self).partial_cmp(<Str as AsRef<$target>>::as_ref(rhs))
                }
            }
        )*
    };
}

impl_generic_as_ref!(str => [StrMut, &str, str, String, Box<str>, Arc<str>, Rc<str>, &mut str, Cow<'_, str>]);
impl_generic_as_ref!([u8] => [&[u8], [u8], Vec<u8>, Box<[u8]>, Bytes, BytesMut, Arc<[u8]>, Rc<[u8]>, &mut [u8], Cow<'_, [u8]>]);

impl PartialEq<Str> for Str {
    fn eq(&self, other: &Str) -> bool {
        <Self as AsRef<str>>::as_ref(self).eq(<Str as AsRef<str>>::as_ref(other))
    }
}
impl Eq for Str {}

impl PartialOrd<Str> for Str {
    fn partial_cmp(&self, rhs: &Str) -> Option<core::cmp::Ordering> {
        Some(self.cmp(rhs))
    }
}
impl Ord for Str {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        <Self as AsRef<str>>::as_ref(self).cmp(<Self as AsRef<str>>::as_ref(other))
    }
}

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
