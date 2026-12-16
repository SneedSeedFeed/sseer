macro_rules! shared_impl {
    ($(
        $(#[$attr:meta])*
        $vis:vis fn $fn_ident:ident(&$slf:ident $(, $arg:ident : $arg_ty:ty)* $(,)?)
            $(-> $ret:ty)?
            $body:block
    )*) => {
        impl $crate::str::immutable::Str {
            $(
                $(#[$attr])*
                $vis fn $fn_ident(&$slf $(, $arg: $arg_ty)*) $(-> $ret)? $body
            )*
        }

        impl $crate::str::mutable::StrMut {
            $(
                $(#[$attr])*
                $vis fn $fn_ident(&$slf $(, $arg: $arg_ty)*) $(-> $ret)? $body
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
