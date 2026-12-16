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
