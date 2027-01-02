//! An `inventory` that collects nothing.
//!
//! Bevy derives reflection for all of its types and submits every one of them
//! here, and what is submitted cannot be left out by the linker. The game never
//! looks a type up by its name, so that was a fifth of the program a browser has
//! to fetch. Bevy's own feature (`reflect_auto_register`) only stops the
//! reading, not the submitting.

#![no_std]

#[macro_export]
macro_rules! submit {
    ($($anything:tt)*) => {};
}

#[macro_export]
macro_rules! collect {
    ($kind:ty) => {};
}

/// `inventory::iter::<T>` is a value, as in the original.
pub enum Nothing<T> {
    #[allow(non_camel_case_types)]
    iter,
    #[doc(hidden)]
    Kind(core::marker::PhantomData<T>, core::convert::Infallible),
}

pub use Nothing::iter;

impl<T: 'static> IntoIterator for Nothing<T> {
    type Item = &'static T;
    type IntoIter = core::iter::Empty<&'static T>;
    fn into_iter(self) -> Self::IntoIter {
        core::iter::empty()
    }
}
