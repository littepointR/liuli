use liuli_nucleo_u545::OledDemo;

fn main() {
    let d = liuli::scene::capacity::<OledDemo>(&Default::default()).unwrap();
    println!("liuli-capacity-v1 {} {} {}", d.nodes, d.depth, d.text_slots);
}
