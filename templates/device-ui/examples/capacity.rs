use device_ui::{Device, DeviceModel};

fn main() {
    let d = liuli::scene::capacity_full::<Device>(&DeviceModel::default()).unwrap();
    println!("{}", d.report());
}
