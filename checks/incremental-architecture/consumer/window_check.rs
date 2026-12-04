use mounted_window::{MountError, Window};

fn run(total: usize) {
    let mut data: Vec<u32> = (0..total as u32).collect();
    let mut mounted: Window<8> = Window::new();
    let mut first = total / 2;
    mounted.mount(&data[first..first + 8]).unwrap();
    let key = data[first + 2];
    let held = mounted.at(2).unwrap();
    assert_eq!(mounted.edit(held, 75), Some(key));
    // Insert above the viewport. Product policy keeps the first visible ID anchored.
    data.insert(0, total as u32);
    first += 1;
    mounted.mount(&data[first..first + 8]).unwrap();
    assert_eq!(mounted.find(key), Some(held));
    data.swap(first + 2, first + 5);
    mounted.mount(&data[first..first + 8]).unwrap();
    assert_eq!(mounted.at(5), Some(held));
    assert_eq!(mounted.read(held), Some((key, Some(75))));
    let committed = mounted.clone();
    assert_eq!(
        mounted.mount(&data[first..first + 9]),
        Err(MountError::Capacity)
    );
    assert_eq!(mounted.mount(&[key, key]), Err(MountError::DuplicateKey));
    assert_eq!(mounted, committed);
    // Model notifications for offscreen IDs never run a row callback.
    let mut evaluations = 0;
    for &id in &data {
        if let Some(h) = mounted.find(id) {
            assert_eq!(mounted.read(h).unwrap().0, id);
            evaluations += 1;
        }
    }
    assert_eq!(evaluations, 8);
    mounted.mount(&data[..8]).unwrap();
    assert_eq!(mounted.edit(held, 30), None);
    for (i, &id) in data.iter().take(8).enumerate() {
        assert_eq!(mounted.read(mounted.at(i).unwrap()), Some((id, None)));
    }
    // Independent view of row identities after deterministic reorder/scroll sequences.
    let mut random = 719_u32;
    for _ in 0..2048 {
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        let begin = random as usize % (total - 8);
        data.swap(begin, begin + 7);
        mounted.mount(&data[begin..begin + 8]).unwrap();
        for (idx, &id) in data[begin..begin + 8].iter().enumerate() {
            assert_eq!(mounted.read(mounted.at(idx).unwrap()).unwrap().0, id);
        }
    }
    println!(
        "{total},8,{evaluations},{},2048",
        core::mem::size_of::<Window<8>>()
    );
}

fn main() {
    println!("model_rows,mounted_rows,callbacks_for_all_keys,host_window_bytes,reorders");
    run(1000);
    run(10000);
}
