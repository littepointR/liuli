mod workload;
use panel::Runtime;
use std::time::Instant;
use workload::{CASES, REPEATS, initialize, workload};

fn main() {
    println!("case,run,ns_per_commit");
    for (case, name) in CASES.iter().enumerate() {
        let mut ui = Runtime::empty();
        initialize(&mut ui, case);
        for run in 0..33 {
            let start = Instant::now();
            for _ in 0..64 {
                workload(&mut ui, case);
            }
            let elapsed = start.elapsed().as_nanos();
            if run > 1 {
                println!(
                    "{name},{},{:.3}",
                    run - 2,
                    elapsed as f64 / (64 * REPEATS) as f64
                );
            }
        }
    }
}
