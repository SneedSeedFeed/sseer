use core::ops::Deref;

use bytes::BytesMut;

use crate::str::immutable::Str;

pub struct StrMut(BytesMut);

impl core::fmt::Debug for StrMut {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.deref().fmt(f)
    }
}

impl Deref for StrMut {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        unsafe { str::from_utf8_unchecked(&self.0) }
    }
}

impl AsRef<str> for StrMut {
    fn as_ref(&self) -> &str {
        self.deref()
    }
}

impl StrMut {
    /// # Safety
    /// Caller must ensure `bytes` contains only valid UTF-8
    pub const unsafe fn from_utf8_unchecked(bytes: BytesMut) -> StrMut {
        StrMut(bytes)
    }

    pub fn into_inner(self) -> BytesMut {
        self.0
    }

    pub const fn as_inner(&self) -> &BytesMut {
        &self.0
    }

    pub fn freeze(self) -> Str {
        // SAFETY: StrMut is guaranteed to always contain valid UTF-8
        unsafe { Str::from_utf8_unchecked(self.into_inner().freeze()) }
    }
}
