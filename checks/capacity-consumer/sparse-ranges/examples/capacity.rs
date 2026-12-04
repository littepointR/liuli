use sparse_range_product::{Meter, NODES, Panel};
fn main() {
    // SwitchingPanel delegates to precisely these two fixed views.
    let plan = liuli::scene::capacity_full::<Panel<false>>(&[5, 5])
        .unwrap()
        .alternative(liuli::scene::capacity_full::<Panel<true>>(&[5, 5]).unwrap())
        .alternative(liuli::scene::capacity_full::<Meter>(&()).unwrap());
    assert_eq!((plan.tree.nodes, plan.aux.property_bindings), (NODES, 2));
    #[cfg(feature = "many-ranges")]
    let plan = plan.alternative(
        liuli::scene::capacity_full::<sparse_range_product::wide::Wide>(&[5, 5]).unwrap(),
    );
    println!("{}", plan.report());
}
