//! Shared structural operations for packed, typed component columns.
use std::ops::{Deref, DerefMut};

/// Exposes component values while the table owns structural changes.
#[derive(Clone, Debug)]
pub struct Column<T>(pub(super) Vec<T>);

impl<T> Deref for Column<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T> DerefMut for Column<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.0
    }
}

macro_rules! packed_table {
    (
        $table:ident, $entity:ident, $row:ident, $row_mut:ident, $iter_mut:ident {
            copy { $first:ident: $first_ty:ty, $($copy:ident: $copy_ty:ty,)* }
            borrow { $($borrow:ident: $borrow_ty:ty,)* }
            $(resource { $($resource:ident: $resource_ty:ty = $initial:expr,)* }
              prepare |$owner:ident, $incoming:ident| $prepare:block)?
        }
    ) => {
        #[derive(Clone, Debug)]
        pub struct $table {
            pub $first: $crate::ecs::table::Column<$first_ty>,
            $(pub $copy: $crate::ecs::table::Column<$copy_ty>,)*
            $(pub $borrow: $crate::ecs::table::Column<$borrow_ty>,)*
            $($($resource: $resource_ty,)*)?
        }

        #[derive(Clone, Copy, Debug)]
        pub struct $row<'a> {
            pub $first: $first_ty,
            $(pub $copy: $copy_ty,)*
            $(pub $borrow: &'a $borrow_ty,)*
            pub(crate) row_lifetime: std::marker::PhantomData<&'a ()>,
        }

        pub struct $row_mut<'a> {
            pub $first: &'a mut $first_ty,
            $(pub $copy: &'a mut $copy_ty,)*
            $(pub $borrow: &'a mut $borrow_ty,)*
        }

        impl $row_mut<'_> {
            pub fn as_ref(&self) -> $row<'_> {
                $row {
                    $first: *self.$first,
                    $($copy: *self.$copy,)*
                    $($borrow: &*self.$borrow,)*
                    row_lifetime: std::marker::PhantomData,
                }
            }
        }

        impl<'a> From<&'a $entity> for $row<'a> {
            fn from(entity: &'a $entity) -> Self {
                Self {
                    $first: entity.$first,
                    $($copy: entity.$copy,)*
                    $($borrow: &entity.$borrow,)*
                    row_lifetime: std::marker::PhantomData,
                }
            }
        }

        impl<'a> From<&'a mut $entity> for $row_mut<'a> {
            fn from(entity: &'a mut $entity) -> Self {
                Self {
                    $first: &mut entity.$first,
                    $($copy: &mut entity.$copy,)*
                    $($borrow: &mut entity.$borrow,)*
                }
            }
        }

        impl<'a> From<&$row<'a>> for $row<'a> {
            fn from(row: &$row<'a>) -> Self { *row }
        }

        impl Default for $table {
            fn default() -> Self {
                Self::with_capacity(0)
            }
        }

        impl $table {
            pub fn new() -> Self {
                Self::default()
            }

            pub fn with_capacity(capacity: usize) -> Self {
                Self {
                    $first: $crate::ecs::table::Column(Vec::with_capacity(capacity)),
                    $($copy: $crate::ecs::table::Column(Vec::with_capacity(capacity)),)*
                    $($borrow: $crate::ecs::table::Column(Vec::with_capacity(capacity)),)*
                    $($($resource: $initial,)*)?
                }
            }

            pub fn len(&self) -> usize { self.$first.len() }
            pub fn is_empty(&self) -> bool { self.$first.is_empty() }
            pub fn capacity(&self) -> usize { self.$first.0.capacity() }
            pub fn capacity_bytes(&self) -> usize {
                self.$first.0.capacity() * size_of::<$first_ty>()
                $(+ self.$copy.0.capacity() * size_of::<$copy_ty>())*
                $(+ self.$borrow.0.capacity() * size_of::<$borrow_ty>())*
            }

            pub fn reserve(&mut self, additional: usize) {
                self.$first.0.reserve(additional);
                $(self.$copy.0.reserve(additional);)*
                $(self.$borrow.0.reserve(additional);)*
            }

            pub fn push(&mut self, entity: $entity) {
                $(let entity = {
                    let $owner = &mut *self;
                    let $incoming = entity;
                    $prepare
                };)?
                self.reserve(1);
                self.$first.0.push(entity.$first);
                $(self.$copy.0.push(entity.$copy);)*
                $(self.$borrow.0.push(entity.$borrow);)*
            }

            pub fn extend(&mut self, entities: impl IntoIterator<Item = $entity>) {
                for entity in entities { self.push(entity); }
            }

            pub fn append(&mut self, entities: &mut Vec<$entity>) {
                self.reserve(entities.len());
                self.extend(entities.drain(..));
            }

            pub fn truncate(&mut self, len: usize) {
                self.$first.0.truncate(len);
                $(self.$copy.0.truncate(len);)*
                $(self.$borrow.0.truncate(len);)*
            }

            pub fn clear(&mut self) { self.truncate(0); }

            #[inline]
            pub fn row(&self, index: usize) -> $row<'_> {
                $row {
                    $first: self.$first[index],
                    $($copy: self.$copy[index],)*
                    $($borrow: &self.$borrow[index],)*
                    row_lifetime: std::marker::PhantomData,
                }
            }

            #[inline]
            pub fn row_mut(&mut self, index: usize) -> $row_mut<'_> {
                $row_mut {
                    $first: &mut self.$first[index],
                    $($copy: &mut self.$copy[index],)*
                    $($borrow: &mut self.$borrow[index],)*
                }
            }

            pub fn get(&self, index: usize) -> Option<$row<'_>> {
                (index < self.len()).then(|| self.row(index))
            }

            pub fn get_mut(&mut self, index: usize) -> Option<$row_mut<'_>> {
                (index < self.len()).then(|| self.row_mut(index))
            }

            pub fn first(&self) -> Option<$row<'_>> { self.get(0) }
            pub fn first_mut(&mut self) -> Option<$row_mut<'_>> { self.get_mut(0) }
            pub fn last(&self) -> Option<$row<'_>> { self.len().checked_sub(1).map(|i| self.row(i)) }
            pub fn last_mut(&mut self) -> Option<$row_mut<'_>> {
                self.len().checked_sub(1).map(|i| self.row_mut(i))
            }

            pub fn iter(&self) -> impl DoubleEndedIterator<Item = $row<'_>> + ExactSizeIterator + Clone {
                (0..self.len()).map(|i| self.row(i))
            }

            pub fn iter_mut(&mut self) -> $iter_mut<'_> {
                $iter_mut {
                    $first: self.$first.iter_mut(),
                    $($copy: self.$copy.iter_mut(),)*
                    $($borrow: self.$borrow.iter_mut(),)*
                }
            }

            pub fn retain(&mut self, mut keep: impl FnMut($row<'_>) -> bool) {
                self.retain_by(|table, slot| keep(table.row(slot)));
            }

            pub fn retain_mut(&mut self, mut keep: impl FnMut($row_mut<'_>) -> bool) {
                self.retain_slots(|table, slot| keep(table.row_mut(slot)));
            }

            /// A column predicate over the current original slot, before rows move.
            /// Do not use slot numbers after compaction; survivor order is preserved.
            pub(crate) fn retain_by(&mut self, mut keep: impl FnMut(&Self, usize) -> bool) {
                self.retain_slots(|table, slot| keep(table, slot));
            }

            fn retain_slots(&mut self, mut keep: impl FnMut(&mut Self, usize) -> bool) {
                let mut write = 0;
                for read in 0..self.len() {
                    if keep(self, read) {
                        if write != read {
                            self.$first.swap(write, read);
                            $(self.$copy.swap(write, read);)*
                            $(self.$borrow.swap(write, read);)*
                        }
                        write += 1;
                    }
                }
                self.truncate(write);
            }
        }

        pub struct $iter_mut<'a> {
            $first: std::slice::IterMut<'a, $first_ty>,
            $($copy: std::slice::IterMut<'a, $copy_ty>,)*
            $($borrow: std::slice::IterMut<'a, $borrow_ty>,)*
        }

        impl<'a> Iterator for $iter_mut<'a> {
            type Item = $row_mut<'a>;

            fn next(&mut self) -> Option<Self::Item> {
                Some($row_mut {
                    $first: self.$first.next()?,
                    $($copy: self.$copy.next()?,)*
                    $($borrow: self.$borrow.next()?,)*
                })
            }

            fn size_hint(&self) -> (usize, Option<usize>) { self.$first.size_hint() }
        }

        impl ExactSizeIterator for $iter_mut<'_> {}
        #[cfg(feature = "architecture-audit")] $crate::ecs::table::__packed_schema!($table, $entity, $row, $row_mut, $iter_mut; [$($owner)?]; [$first: $first_ty $(, $copy: $copy_ty)*]; [$($borrow: $borrow_ty),*]);
        impl FromIterator<$entity> for $table {
            fn from_iter<T: IntoIterator<Item = $entity>>(entities: T) -> Self {
                let mut table = Self::default();
                table.extend(entities);
                table
            }
        }
    };
}

pub(crate) use packed_table;

#[cfg(feature = "architecture-audit")]
macro_rules! __packed_schema {
    (
        $table:ident, $entity:ident, $row:ident, $row_mut:ident, $iter_mut:ident;
        [$($owner:ident)?];
        [$first:ident: $first_ty:ty $(, $copy:ident: $copy_ty:ty)*];
        [$($borrow:ident: $borrow_ty:ty),*]
    ) => {
        // Use the same names and types that declare the component columns.
        #[cfg(feature = "architecture-audit")]
        impl $table {
            #[doc(hidden)]
            #[allow(dead_code, clippy::type_complexity)]
            pub(crate) const __S013_SHAPE: (
                [&'static str; 5], &'static [&'static str],
                &'static [(&'static str, &'static str, bool)],
            ) = (
                [stringify!($table), stringify!($entity), stringify!($row),
                 stringify!($row_mut), stringify!($iter_mut)],
                &[$(stringify!($owner),)?],
                &[
                    (stringify!($first), stringify!($first_ty), false),
                    $((stringify!($copy), stringify!($copy_ty), false),)*
                    $((stringify!($borrow), stringify!($borrow_ty), true),)*
                ],
            );
        }
    };
}

#[cfg(feature = "architecture-audit")]
pub(crate) use __packed_schema;
