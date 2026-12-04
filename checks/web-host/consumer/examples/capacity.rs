fn main() {
    let demand = liuli::scene::capacity_full_for::<web_alarms::App>(
        &liuli_alarms::Model::new(536),
        liuli::prelude::Size::new(240, 536),
    )
    .unwrap();
    println!("{}", demand.report());
}
