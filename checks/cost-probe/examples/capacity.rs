#[cfg_attr(not(feature = "routed-reading"), path = "../src/label.rs")]
#[cfg_attr(feature = "routed-reading", path = "../src/reading.rs")]
mod label;

fn main() {
    let demand = liuli::scene::capacity_full::<label::Label>(&Default::default()).unwrap();
    println!("{}", demand.report());
    println!(
        "liuli-aux-v1 USED_NODE_KINDS={}",
        demand.aux.node_kinds_mask
    );
}
