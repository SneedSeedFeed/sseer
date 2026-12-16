macro_rules! shared_impl {
    ($(
        $(#[$attr:meta])*
        $vis:vis fn $fn_ident:ident($($args:tt)*)
            $(-> $ret:ty)?
            $body:block
    )*) => {
        impl $crate::str::immutable::Str {
            $(
                $(#[$attr])*
                $vis fn $fn_ident($($args)*) $(-> $ret)? $body
            )*
        }

        impl $crate::str::mutable::StrMut {
            $(
                $(#[$attr])*
                $vis fn $fn_ident($($args)*) $(-> $ret)? $body
            )*
        }
    };
}

shared_impl! {
    /// Returns the length in bytes.
    pub fn len(&self) -> usize {
        self.as_inner().len()
    }

    /// Returns `true` if the string is empty.
    pub fn is_empty(&self) -> bool {
        self.as_inner().is_empty()
    }

    /// Splits `self` in two at byte index `at`, returning `[0, at)` and leaving `[at, len)` in `self`.
    ///
    /// O(1), both halves share the same allocation.
    ///
    /// # Panics
    /// If `at` is not on a char boundary or is past the end of the string.
    #[track_caller]
    #[must_use = "this returns the front half, removing it from `self`"]
    pub fn split_to(&mut self, at: usize) -> Self {
        assert!(self.is_char_boundary(at), "byte index {at} is out of bounds or not a char boundary");
        // both halves are valid UTF-8 because we split on a char boundary
        Self(self.0.split_to(at))
    }

    /// Splits `self` in two at byte index `at`, returning `[at, len)` and leaving `[0, at)` in `self`.
    ///
    /// O(1), both halves share the same allocation.
    ///
    /// # Panics
    /// If `at` is not on a char boundary or is past the end of the string.
    #[track_caller]
    #[must_use = "consider `truncate` if you don't need the other half"]
    pub fn split_off(&mut self, at: usize) -> Self {
        assert!(self.is_char_boundary(at), "byte index {at} is out of bounds or not a char boundary");
        // both halves are valid UTF-8 because we split on a char boundary
        Self(self.0.split_off(at))
    }

    /// Shortens the string to `len` bytes, does nothing if `len` is greater than or equal to the current length.
    ///
    /// # Panics
    /// If `len` is within the string but not on a char boundary.
    #[track_caller]
    pub fn truncate(&mut self, len: usize) {
        if len < self.len() {
            assert!(self.is_char_boundary(len), "byte index {len} is not a char boundary");
            self.0.truncate(len);
        }
    }

    /// Empties the string.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

// like having a T: AsRef<R> bound without the orphan rule threatening my life
macro_rules! impl_generic_as_ref {
    ($slf:ty, $target:ty => [$($ty:ty),*]) => {
        $(
            impl PartialEq<$ty> for $slf {
                fn eq(&self, other: &$ty) -> bool {
                    <Self as AsRef<$target>>::as_ref(self).eq(<$ty as AsRef<$target>>::as_ref(other))
                }
            }

            impl PartialEq<$slf> for $ty {
                fn eq(&self, other: &$slf) -> bool {
                    <Self as AsRef<$target>>::as_ref(self).eq(<$slf as AsRef<$target>>::as_ref(other))
                }
            }

            impl PartialOrd<$ty> for $slf {
                fn partial_cmp(&self, rhs: &$ty) -> Option<core::cmp::Ordering> {
                    <Self as AsRef<$target>>::as_ref(self).partial_cmp(<$ty as AsRef<$target>>::as_ref(rhs))
                }
            }

            impl PartialOrd<$slf> for $ty {
                fn partial_cmp(&self, rhs: &$slf) -> Option<core::cmp::Ordering> {
                    <Self as AsRef<$target>>::as_ref(self).partial_cmp(<$slf as AsRef<$target>>::as_ref(rhs))
                }
            }
        )*
    };
}

pub(super) use impl_generic_as_ref;

#[cfg(test)]
mod tests {
    use crate::str::{immutable::Str, mutable::StrMut};

    macro_rules! shared_tests {
        ($($module:ident => $ty:ty),*) => {
            $(
                mod $module {
                    use super::*;

                    #[test]
                    fn split() {
                        let mut s = <$ty>::from("a👍b");
                        assert_eq!(s.split_to(1), "a");
                        assert_eq!(s, "👍b");
                        assert_eq!(s.split_off(4), "b");
                        assert_eq!(s, "👍");
                        assert_eq!(s.split_to(0), "");
                        assert_eq!(s.split_off(4), "");
                        assert_eq!(s.split_to(4), "👍");
                        assert_eq!(s, "");
                    }

                    #[test]
                    #[should_panic(expected = "char boundary")]
                    fn split_to_checks_char_boundaries() {
                        let _ = <$ty>::from("👍").split_to(1);
                    }

                    #[test]
                    #[should_panic(expected = "char boundary")]
                    fn split_off_checks_char_boundaries() {
                        let _ = <$ty>::from("👍").split_off(1);
                    }

                    #[test]
                    #[should_panic(expected = "out of bounds")]
                    fn split_off_checks_len() {
                        let _ = <$ty>::from("a").split_off(2);
                    }

                    #[test]
                    fn truncate() {
                        let mut s = <$ty>::from("a👍");
                        s.truncate(100);
                        assert_eq!(s, "a👍");
                        s.truncate(1);
                        assert_eq!(s, "a");
                        s.clear();
                        assert_eq!(s, "");
                    }

                    #[test]
                    #[should_panic(expected = "char boundary")]
                    fn truncate_checks_char_boundaries() {
                        <$ty>::from("👍").truncate(1);
                    }
                }
            )*
        };
    }

    shared_tests!(str => Str, str_mut => StrMut);

    // `BytesMut::split_off` allows splitting past the length but within capacity, we don't
    #[test]
    #[should_panic(expected = "out of bounds")]
    fn str_mut_split_off_ignores_capacity() {
        let mut s = StrMut::with_capacity(16);
        s.push('a');
        let _ = s.split_off(8);
    }
}
