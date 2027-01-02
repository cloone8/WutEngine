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

    <(&mut CompA, &CompB, &mut CompC, &CompD, &mut CompE, &CompF) as Queryable>::register_borrows(
        &mut shared,
        &mut exclusive,
    )
    .expect("No clashing borrows");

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
    register::<Without<&mut CompA, &mut CompA>>().expect("`Without` should not borrow its filter");
    register::<(&mut CompA, Satisfies<&CompA>)>().expect("`Satisfies` should not borrow");
}
