use serde_core::{
    Serializer,
    de::{Error as DeError, Visitor},
    ser::Serialize,
};

use crate::str::{Str, StrMut};

macro_rules! impl_serde {
    ([$($ty:ty),*]) => {
        $(
            impl<'de> serde_core::Deserialize<'de> for $ty {
                fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
                where
                    D: serde_core::Deserializer<'de>,
                {
                    struct StrVis;

                    impl<'de> Visitor<'de> for StrVis {
                        type Value = $ty;

                        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                            formatter.write_str("valid utf-8 bytes / string")
                        }

                        fn visit_borrowed_bytes<E>(self, v: &'de [u8]) -> Result<Self::Value, E>
                        where
                            E: DeError,
                        {
                            self.visit_bytes(v)
                        }

                        fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Self::Value, E>
                        where
                            E: DeError,
                        {
                            <$ty>::try_from(v).map_err(DeError::custom)
                        }

                        fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
                        where
                            E: DeError,
                        {
                            <$ty>::copy_from_slice(v).map_err(DeError::custom)
                        }

                        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
                        where
                            E: DeError,
                        {
                            Ok(<$ty>::copy_from_str(v))
                        }

                        fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
                        where
                            E: DeError,
                        {
                            Ok(<$ty>::from(v))
                        }

                        fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
                        where
                            E: DeError,
                        {
                            Ok(<$ty>::copy_from_str(v))
                        }
                    }

                    deserializer.deserialize_string(StrVis)
                }
            }

            impl Serialize for $ty {
                fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                where
                    S: Serializer,
                {
                    serializer.serialize_str(self)
                }
            }
        )*
    };
}

impl_serde!([Str, StrMut]);
