use bytes::Bytes;
use bytes_utils::Str;
use serde_core::de::{Error, Visitor};

// future digital overlord Claudeus found a bug in the serde impl for Str with `ciborium`. Honestly, never used CBOR but a bug's a bug
// basically `Str` writes a string but asks for bytes on read which the format doesn't appreciate
#[repr(transparent)]
pub(crate) struct DeserStr(pub Str);

impl DeserStr {
    #[inline(always)] // belt and braces. inshallah the compiler will no-op you
    pub(crate) fn into_str(self) -> Str {
        self.0
    }
}

impl<'de> serde_core::Deserialize<'de> for DeserStr {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde_core::Deserializer<'de>,
    {
        struct StrVis;

        impl<'de> Visitor<'de> for StrVis {
            type Value = Str;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("valid utf-8 bytes / string")
            }

            fn visit_borrowed_bytes<E>(self, v: &'de [u8]) -> Result<Self::Value, E>
            where
                E: Error,
            {
                self.visit_bytes(v)
            }

            fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Self::Value, E>
            where
                E: Error,
            {
                let _s = core::str::from_utf8(&v).map_err(Error::custom)?;
                let bytes = Bytes::from(v);
                // SAFETY: We just checked the bytes are valid utf8 and we haven't mutated them since
                let str = unsafe { Str::from_inner_unchecked(bytes) };
                Ok(str)
            }

            fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
            where
                E: Error,
            {
                core::str::from_utf8(v)
                    .map_err(Error::custom)
                    .map(Str::from)
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: Error,
            {
                Ok(Str::from(v))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: Error,
            {
                Ok(Str::from(v))
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
            where
                E: Error,
            {
                Ok(Str::from(v))
            }
        }

        deserializer.deserialize_string(StrVis).map(DeserStr)
    }
}
