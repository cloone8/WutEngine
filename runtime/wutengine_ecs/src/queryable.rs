//! [`Queryable`] trait definition and implementations

use core::any::TypeId;
use core::any::type_name;
use core::marker::PhantomData;
use std::collections::HashSet;

use crate::component::Component;
use crate::entity::Entity;

mod _private {
    /// Trait used for sealing [`super::Queryable`]
    pub trait Sealed {}
}

/// What the [`hecs::Query`] behind `Q` yields for each matching entity
type HecsItem<'a, Q> = <<Q as Queryable>::HecsQuery as hecs::Query>::Item<'a>;

/// Helper trait that allows for better runtime scheduling of ECS systems
/// Should not be implemented by hand. Is automatically implemented for all valid types.
pub trait Queryable: _private::Sealed {
    /// The amount of shared borrows, for preallocation purposes
    const NUM_SHARED_BORROWS: usize;

    /// The amount of exclusive borrows, for preallocation purposes
    const NUM_EXCLUSIVE_BORROWS: usize;

    /// Implementation detail. The [`hecs::Query`] this corresponds to
    type HecsQuery: hecs::Query;

    /// What a system receives for each entity that matches this query
    type Item<'a>;

    /// Adds the borrows of this query to their corresponding maps. If the query would result in
    /// clashing borrows, reports that instead and leaves the provided maps in an incomplete
    /// state.
    fn register_borrows(
        shared: &mut HashSet<TypeId>,
        exclusive: &mut HashSet<TypeId>,
    ) -> Result<(), RegisterErr>;

    /// Implementation detail. Converts what [`Self::HecsQuery`] yields into [`Self::Item`], so that no
    /// [`hecs`] types reach the systems
    fn convert_item(item: HecsItem<'_, Self>) -> Self::Item<'_>;
}

/// An error detected while registering borrows in a [`Queryable`]
#[derive(Debug, Clone, Copy, derive_more::Display, derive_more::Error)]
pub enum RegisterErr {
    /// A type is borrowed mutably more than once in a query
    #[display("Type {_0} is borrowed mutably more than once")]
    DoubleMut(#[error(not(source))] &'static str),

    /// A type is borrowed both read-only and mutable in a query
    #[display("Type {_0} is borrowed both read-only and mutably")]
    ReadOnlyMut(#[error(not(source))] &'static str),
}

impl<T> _private::Sealed for &T where T: Component {}
impl<T> Queryable for &T
where
    T: Component,
{
    const NUM_SHARED_BORROWS: usize = 1;
    const NUM_EXCLUSIVE_BORROWS: usize = 0;
    type HecsQuery = Self;
    type Item<'a> = &'a T;

    #[inline]
    fn register_borrows(
        shared: &mut HashSet<TypeId>,
        exclusive: &mut HashSet<TypeId>,
    ) -> Result<(), RegisterErr> {
        let type_id = TypeId::of::<T>();

        if exclusive.contains(&type_id) {
            return Err(RegisterErr::ReadOnlyMut(type_name::<T>()));
        }

        shared.insert(TypeId::of::<T>());

        Ok(())
    }

    #[inline]
    fn convert_item(item: HecsItem<'_, Self>) -> Self::Item<'_> {
        item
    }
}

impl<T> _private::Sealed for &mut T where T: Component {}
impl<T> Queryable for &mut T
where
    T: Component,
{
    const NUM_SHARED_BORROWS: usize = 0;
    const NUM_EXCLUSIVE_BORROWS: usize = 1;
    type HecsQuery = Self;
    type Item<'a> = &'a mut T;

    #[inline]
    fn register_borrows(
        shared: &mut HashSet<TypeId>,
        exclusive: &mut HashSet<TypeId>,
    ) -> Result<(), RegisterErr> {
        let type_id = TypeId::of::<T>();

        if shared.contains(&type_id) {
            return Err(RegisterErr::ReadOnlyMut(type_name::<T>()));
        }

        if !exclusive.insert(TypeId::of::<T>()) {
            return Err(RegisterErr::DoubleMut(type_name::<T>()));
        }

        Ok(())
    }

    #[inline]
    fn convert_item(item: HecsItem<'_, Self>) -> Self::Item<'_> {
        item
    }
}

impl _private::Sealed for Entity {}
impl Queryable for Entity {
    const NUM_SHARED_BORROWS: usize = 0;
    const NUM_EXCLUSIVE_BORROWS: usize = 0;
    type HecsQuery = hecs::Entity;
    type Item<'a> = Entity;

    #[inline]
    fn register_borrows(
        shared: &mut HashSet<TypeId>,
        exclusive: &mut HashSet<TypeId>,
    ) -> Result<(), RegisterErr> {
        _ = shared;
        _ = exclusive;

        Ok(())
    }

    #[inline]
    fn convert_item(item: HecsItem<'_, Self>) -> Self::Item<'_> {
        Entity(item)
    }
}

impl<T> _private::Sealed for Option<T> where T: Queryable {}
impl<T> Queryable for Option<T>
where
    T: Queryable,
{
    const NUM_SHARED_BORROWS: usize = T::NUM_SHARED_BORROWS;
    const NUM_EXCLUSIVE_BORROWS: usize = T::NUM_EXCLUSIVE_BORROWS;
    type HecsQuery = Option<T::HecsQuery>;
    type Item<'a> = Option<T::Item<'a>>;

    #[inline]
    fn register_borrows(
        shared: &mut HashSet<TypeId>,
        exclusive: &mut HashSet<TypeId>,
    ) -> Result<(), RegisterErr> {
        T::register_borrows(shared, exclusive)
    }

    #[inline]
    fn convert_item(item: HecsItem<'_, Self>) -> Self::Item<'_> {
        item.map(T::convert_item)
    }
}

/// Matches entities that match `L`, `R`, or both.
///
/// Used both as the query, and as what that query yields for each entity
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Or<L, R> {
    /// The entity matches only `L`
    Left(L),

    /// The entity matches only `R`
    Right(R),

    /// The entity matches both `L` and `R`
    Both(L, R),
}

impl<L, R> _private::Sealed for Or<L, R>
where
    L: Queryable,
    R: Queryable,
{
}

impl<L, R> Queryable for Or<L, R>
where
    L: Queryable,
    R: Queryable,
{
    const NUM_SHARED_BORROWS: usize = const {
        if L::NUM_SHARED_BORROWS > R::NUM_SHARED_BORROWS {
            L::NUM_SHARED_BORROWS
        } else {
            R::NUM_SHARED_BORROWS
        }
    };

    const NUM_EXCLUSIVE_BORROWS: usize = const {
        if L::NUM_EXCLUSIVE_BORROWS > R::NUM_EXCLUSIVE_BORROWS {
            L::NUM_EXCLUSIVE_BORROWS
        } else {
            R::NUM_EXCLUSIVE_BORROWS
        }
    };

    type HecsQuery = hecs::Or<L::HecsQuery, R::HecsQuery>;
    type Item<'a> = Or<L::Item<'a>, R::Item<'a>>;

    #[inline]
    fn register_borrows(
        shared: &mut HashSet<TypeId>,
        exclusive: &mut HashSet<TypeId>,
    ) -> Result<(), RegisterErr> {
        L::register_borrows(shared, exclusive)?;
        R::register_borrows(shared, exclusive)?;

        Ok(())
    }

    #[inline]
    fn convert_item(item: HecsItem<'_, Self>) -> Self::Item<'_> {
        match item {
            hecs::Or::Left(left) => Or::Left(L::convert_item(left)),
            hecs::Or::Right(right) => Or::Right(R::convert_item(right)),
            hecs::Or::Both(left, right) => Or::Both(L::convert_item(left), R::convert_item(right)),
        }
    }
}

/// Match all entities, yielding `bool`s indicating whether each
/// satisfies the query `T`.
///
/// Faster than [`Option<T>`]
#[derive(derive_more::Debug)]
#[debug("Satisfies")]
pub struct Satisfies<T>(PhantomData<T>);

impl<T> _private::Sealed for Satisfies<T> where T: Queryable {}
impl<T> Queryable for Satisfies<T>
where
    T: Queryable,
{
    const NUM_SHARED_BORROWS: usize = 0;
    const NUM_EXCLUSIVE_BORROWS: usize = 0;

    type HecsQuery = hecs::Satisfies<T::HecsQuery>;
    type Item<'a> = bool;

    #[inline]
    fn register_borrows(
        _shared: &mut HashSet<TypeId>,
        _exclusive: &mut HashSet<TypeId>,
    ) -> Result<(), RegisterErr> {
        Ok(())
    }

    #[inline]
    fn convert_item(item: HecsItem<'_, Self>) -> Self::Item<'_> {
        item
    }
}

/// Transforms query `Q` by skipping entities not satisfying query `R`
#[derive(derive_more::Debug)]
#[debug("With")]
pub struct With<Q, R>(PhantomData<(Q, R)>);

impl<Q, R> _private::Sealed for With<Q, R>
where
    Q: Queryable,
    R: Queryable,
{
}

impl<Q, R> Queryable for With<Q, R>
where
    Q: Queryable,
    R: Queryable,
{
    const NUM_SHARED_BORROWS: usize = Q::NUM_SHARED_BORROWS;
    const NUM_EXCLUSIVE_BORROWS: usize = Q::NUM_EXCLUSIVE_BORROWS;

    type HecsQuery = hecs::With<Q::HecsQuery, R::HecsQuery>;
    type Item<'a> = Q::Item<'a>;

    #[inline]
    fn register_borrows(
        shared: &mut HashSet<TypeId>,
        exclusive: &mut HashSet<TypeId>,
    ) -> Result<(), RegisterErr> {
        Q::register_borrows(shared, exclusive)
    }

    #[inline]
    fn convert_item(item: HecsItem<'_, Self>) -> Self::Item<'_> {
        Q::convert_item(item)
    }
}

/// Transforms query `Q` by skipping entities satisfying query `R`
#[derive(derive_more::Debug)]
#[debug("Without")]
pub struct Without<Q, R>(PhantomData<(Q, R)>);

impl<Q, R> _private::Sealed for Without<Q, R>
where
    Q: Queryable,
    R: Queryable,
{
}

impl<Q, R> Queryable for Without<Q, R>
where
    Q: Queryable,
    R: Queryable,
{
    const NUM_SHARED_BORROWS: usize = Q::NUM_SHARED_BORROWS;
    const NUM_EXCLUSIVE_BORROWS: usize = Q::NUM_EXCLUSIVE_BORROWS;

    type HecsQuery = hecs::Without<Q::HecsQuery, R::HecsQuery>;
    type Item<'a> = Q::Item<'a>;

    #[inline]
    fn register_borrows(
        shared: &mut HashSet<TypeId>,
        exclusive: &mut HashSet<TypeId>,
    ) -> Result<(), RegisterErr> {
        Q::register_borrows(shared, exclusive)
    }

    #[inline]
    fn convert_item(item: HecsItem<'_, Self>) -> Self::Item<'_> {
        Q::convert_item(item)
    }
}

/// Generates tuple implementations for [`Queryable`]
macro_rules! queryable_tuples {
    ($t:ident) => {
        impl<$t> _private::Sealed for ($t,)
        where
            $t: Queryable
        {}

        impl<$t> Queryable for ($t,)
        where
            $t: Queryable,
        {
            const NUM_SHARED_BORROWS: usize = $t::NUM_SHARED_BORROWS;
            const NUM_EXCLUSIVE_BORROWS: usize = $t::NUM_EXCLUSIVE_BORROWS;

            type HecsQuery = ($t::HecsQuery,);
            type Item<'a> = ($t::Item<'a>,);

            #[inline]
            fn register_borrows(shared: &mut HashSet<TypeId>, exclusive: &mut HashSet<TypeId>) -> Result<(), RegisterErr> {
                $t::register_borrows(shared, exclusive)
            }

            #[inline]
            fn convert_item((item,): HecsItem<'_, Self>) -> Self::Item<'_> {
                ($t::convert_item(item),)
            }
        }
    };

    ($t:ident, $($others:ident),*) => {
        impl<$t, $($others),*> _private::Sealed for ($t, $($others),*)
        where
            $t: Queryable,
            $($others: Queryable),*
        {}

        impl<$t, $($others),*> Queryable for ($t, $($others),*)
        where
            $t: Queryable,
            $($others: Queryable),*
        {
            const NUM_SHARED_BORROWS: usize = $t::NUM_SHARED_BORROWS  $(+ $others::NUM_SHARED_BORROWS)*;
            const NUM_EXCLUSIVE_BORROWS: usize = $t::NUM_EXCLUSIVE_BORROWS  $(+ $others::NUM_EXCLUSIVE_BORROWS)*;

            type HecsQuery = ($t::HecsQuery, $($others::HecsQuery),*);
            type Item<'a> = ($t::Item<'a>, $($others::Item<'a>),*);

            #[inline]
            fn register_borrows(shared: &mut HashSet<TypeId>, exclusive: &mut HashSet<TypeId>) -> Result<(), RegisterErr> {
                $t::register_borrows(shared, exclusive)?;
                $($others::register_borrows(shared, exclusive)?);*;

                Ok(())
            }

            #[inline]
            #[expect(non_snake_case, reason = "Each item is named after its type parameter")]
            fn convert_item(($t, $($others),*): HecsItem<'_, Self>) -> Self::Item<'_> {
                ($t::convert_item($t), $($others::convert_item($others)),*)
            }
        }

        queryable_tuples!($($others),*);
    };
}

queryable_tuples!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O);

#[cfg(test)]
mod test {
    use core::any::TypeId;
    use core::any::type_name;
    use std::collections::HashSet;

    use super::Or;
    use super::Queryable;
    use super::RegisterErr;
    use super::Satisfies;
    use super::With;
    use super::Without;
    use crate::component::Component;

    struct CompA;
    struct CompB;
    struct CompC;
    struct CompD;
    struct CompE;
    struct CompF;
    struct CompG;
    struct Dummy;
    struct Invalid;

    impl Component for CompA {}
    impl Component for CompB {}
    impl Component for CompC {}
    impl Component for CompD {}
    impl Component for CompE {}
    impl Component for CompF {}
    impl Component for CompG {}
    impl Component for Dummy {}
    impl Component for Invalid {}

    const A_TID: TypeId = TypeId::of::<CompA>();
    const B_TID: TypeId = TypeId::of::<CompB>();
    const C_TID: TypeId = TypeId::of::<CompC>();
    const D_TID: TypeId = TypeId::of::<CompD>();
    const E_TID: TypeId = TypeId::of::<CompE>();
    const F_TID: TypeId = TypeId::of::<CompF>();
    const G_TID: TypeId = TypeId::of::<CompG>();
    const DUMMY_TID: TypeId = TypeId::of::<Dummy>();
    const INVALID_TID: TypeId = TypeId::of::<Invalid>();

    #[test]
    fn test_readonly() {
        let mut shared = HashSet::new();
        let mut exclusive = HashSet::new();

        <(&CompA, &CompB, &CompC, &CompD, &CompE, &CompF) as Queryable>::register_borrows(
            &mut shared,
            &mut exclusive,
        )
        .expect("No clashing borrows");

        assert!(exclusive.is_empty(), "No exclusive borrows present");

        assert_eq!(6, shared.len(), "Incorrect amount of shared borrows");
        assert_eq!(6, shared.len(), "Incorrect amount of shared borrows");

        assert!(shared.contains(&A_TID));
        assert!(shared.contains(&B_TID));
        assert!(shared.contains(&C_TID));
        assert!(shared.contains(&D_TID));
        assert!(shared.contains(&E_TID));
        assert!(shared.contains(&F_TID));
    }

    #[test]
    fn test_writeonly() {
        let mut shared = HashSet::new();
        let mut exclusive = HashSet::new();

        <(
            &mut CompA,
            &mut CompB,
            &mut CompC,
            &mut CompD,
            &mut CompE,
            &mut CompF,
        ) as Queryable>::register_borrows(&mut shared, &mut exclusive)
        .expect("No clashing borrows");

        assert!(shared.is_empty(), "No shared borrows present");

        assert_eq!(6, exclusive.len(), "Incorrect amount of exclusive borrows");

        assert!(exclusive.contains(&A_TID));
        assert!(exclusive.contains(&B_TID));
        assert!(exclusive.contains(&C_TID));
        assert!(exclusive.contains(&D_TID));
        assert!(exclusive.contains(&E_TID));
        assert!(exclusive.contains(&F_TID));
    }

    #[test]
    fn test_mixed() {
        let mut shared = HashSet::new();
        let mut exclusive = HashSet::new();

        <(
            &mut CompA,
            &CompB,
            &mut CompC,
            &CompD,
            &mut CompE,
            &CompF,
        ) as Queryable>::register_borrows(&mut shared, &mut exclusive).expect("No clashing borrows");

        assert_eq!(3, shared.len(), "Incorrect amount of shared borrows");
        assert_eq!(3, exclusive.len(), "Incorrect amount of exclusive borrows");

        assert!(exclusive.contains(&A_TID));
        assert!(shared.contains(&B_TID));
        assert!(exclusive.contains(&C_TID));
        assert!(shared.contains(&D_TID));
        assert!(exclusive.contains(&E_TID));
        assert!(shared.contains(&F_TID));
    }

    #[test]
    fn test_nested() {
        let mut shared = HashSet::new();
        let mut exclusive = HashSet::new();

        <(
            Option<&mut CompA>,
            With<&CompB, &Dummy>,
            Without<&mut CompC, &Dummy>,
            Or<&CompD, &mut CompE>,
            Satisfies<&Invalid>,
            (&mut CompF, &CompG),
        ) as Queryable>::register_borrows(&mut shared, &mut exclusive)
        .expect("No clashing borrows");

        assert_eq!(3, shared.len(), "Incorrect amount of shared borrows");
        assert_eq!(4, exclusive.len(), "Incorrect amount of exclusive borrows");

        // Option<>
        assert!(exclusive.contains(&A_TID));
        assert!(!shared.contains(&A_TID));

        // With<>
        assert!(shared.contains(&B_TID));
        assert!(!shared.contains(&DUMMY_TID));
        assert!(!exclusive.contains(&B_TID));
        assert!(!exclusive.contains(&DUMMY_TID));

        // Without<>
        assert!(!shared.contains(&C_TID));
        assert!(!shared.contains(&DUMMY_TID));
        assert!(exclusive.contains(&C_TID));
        assert!(!exclusive.contains(&DUMMY_TID));

        // Or<>
        assert!(shared.contains(&D_TID));
        assert!(!exclusive.contains(&D_TID));
        assert!(!shared.contains(&E_TID));
        assert!(exclusive.contains(&E_TID));

        // Satisfies<>
        assert!(!shared.contains(&INVALID_TID));
        assert!(!exclusive.contains(&INVALID_TID));

        // Tuple()
        assert!(!shared.contains(&F_TID));
        assert!(exclusive.contains(&F_TID));
        assert!(shared.contains(&G_TID));
        assert!(!exclusive.contains(&G_TID));
    }

    #[test]
    fn test_deep_nested() {
        let mut shared = HashSet::new();
        let mut exclusive = HashSet::new();

        <(
            With<Option<Or<(&CompA, &mut CompB), Option<(&CompC, &mut CompD)>>>, &Dummy>,
        ) as Queryable>::register_borrows(&mut shared, &mut exclusive).expect("No clashing borrows");

        assert_eq!(2, shared.len());
        assert_eq!(2, exclusive.len());

        assert!(shared.contains(&A_TID));
        assert!(exclusive.contains(&B_TID));
        assert!(shared.contains(&C_TID));
        assert!(exclusive.contains(&D_TID));
        assert!(!shared.contains(&DUMMY_TID));
        assert!(!exclusive.contains(&DUMMY_TID));
    }

    /// Registers the borrows of only `Q`, and returns the result
    fn register<Q: Queryable>() -> Result<(), RegisterErr> {
        Q::register_borrows(&mut HashSet::new(), &mut HashSet::new())
    }

    /// Asserts that registering `Q` fails because [`CompA`] is borrowed both read-only and mutably
    #[track_caller]
    fn assert_read_only_mut<Q: Queryable>() {
        let result = register::<Q>();

        assert!(
            matches!(result, Err(RegisterErr::ReadOnlyMut(name)) if name == type_name::<CompA>()),
            "Wrong result for {}: {result:?}",
            type_name::<Q>()
        );
    }

    /// Asserts that registering `Q` fails because [`CompA`] is borrowed mutably more than once
    #[track_caller]
    fn assert_double_mut<Q: Queryable>() {
        let result = register::<Q>();

        assert!(
            matches!(result, Err(RegisterErr::DoubleMut(name)) if name == type_name::<CompA>()),
            "Wrong result for {}: {result:?}",
            type_name::<Q>()
        );
    }

    /// Clashes are found in either order, and through every type that passes on the borrows of its parts
    #[test]
    fn test_clashing_borrows() {
        assert_read_only_mut::<(&CompA, &mut CompA)>();
        assert_read_only_mut::<(&mut CompA, &CompA)>();
        assert_double_mut::<(&mut CompA, &mut CompA)>();

        assert_read_only_mut::<(&CompB, Option<&mut CompA>, &CompC, (&CompD, &CompA))>();
        assert_read_only_mut::<Or<&CompA, &mut CompA>>();
        assert_double_mut::<(With<&mut CompA, &CompB>, Without<&mut CompA, &Dummy>)>();
    }

    /// Reading a component more than once is fine, and filters don't borrow what they filter on
    #[test]
    fn test_non_clashing_borrows() {
        register::<(&CompA, &CompA)>().expect("Reading twice should not clash");

        register::<With<&mut CompA, &CompA>>().expect("`With` should not borrow its filter");
        register::<Without<&mut CompA, &mut CompA>>()
            .expect("`Without` should not borrow its filter");
        register::<(&mut CompA, Satisfies<&CompA>)>().expect("`Satisfies` should not borrow");
    }
}
