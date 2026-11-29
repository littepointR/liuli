use liuli::prelude::*;
fn main() {
    let demand = <web_alarms::App as App>::view(&liuli_alarms::Model::new(536))
        .static_demand()
        .unwrap();
    println!(
        "liuli-capacity-v1 {} {} {}",
        demand.nodes, demand.depth, demand.text_slots
    );
}
