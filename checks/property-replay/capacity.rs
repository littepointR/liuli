use liuli::{component::FullDemand, prelude::*, scene::capacity_full};
use local_update::{Bench, Model, TRACE};

fn main() {
    let mut peak = FullDemand::default();
    for width in [128, 800] {
        for scale in 0..3 {
            let mut model = Model::new(width, scale);
            for frame in 0..TRACE.len() {
                Bench::update(&mut model, frame, InstantMs(frame as u64 * 16));
                let demand = capacity_full::<Bench>(&model).unwrap();
                peak.tree = peak.tree.alternative(demand.tree);
                peak.aux = peak.aux.alternative(demand.aux);
            }
        }
    }
    println!("{}", peak.report());
}
