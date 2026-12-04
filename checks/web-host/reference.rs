use liuli::prelude::*;
use liuli_alarms::Model;
use liuli_sim::{session::AppSession, trace::compare_rebuilt_trace};
use std::io::{BufWriter, Write};

fn main() {
    let mut args = std::env::args().skip(1);
    let trace = std::fs::read_to_string(args.next().unwrap()).unwrap();
    let mut out = BufWriter::new(std::fs::File::create(args.next().unwrap()).unwrap());
    let mount = |store| {
        AppSession::<web_alarms::App>::new(
            store,
            Model::new(536),
            FontSet::single(web_alarms::font()),
            Size::new(240, 536),
            InstantMs(0),
            true,
        )
        .unwrap()
    };
    let mut storage = Box::new(Storage::new());
    let mut reference_storage = Box::new(Storage::new());
    let mut session = mount(&mut storage);
    let mut reference = mount(&mut reference_storage);
    let mut rows = trace.lines();
    assert_eq!(rows.next(), Some("liuli-trace 1"));
    for row in std::iter::once(None).chain(rows.map(Some)) {
        if let Some(row) = row {
            compare_rebuilt_trace(
                &mut session,
                &mut reference,
                &format!("liuli-trace 1\n{row}"),
            )
            .unwrap();
        }
        for &pixel in reference.screen().words() {
            let c = rgb565_u16_to_rgb888(pixel);
            out.write_all(&[c.r, c.g, c.b, 255]).unwrap();
        }
    }
    out.flush().unwrap();
}
