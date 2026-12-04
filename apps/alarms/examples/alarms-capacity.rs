fn main() {
    let d =
        liuli::scene::capacity_full_for::<liuli_alarms::AlarmApp<{ liuli_alarms::LIST_VIEWPORT }>>(
            &liuli_alarms::Model::new(536),
            liuli::prelude::Size::new(240, 536),
        )
        .unwrap();
    println!("{}", d.report());
}
