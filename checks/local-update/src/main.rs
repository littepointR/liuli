#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]
#[cfg(not(target_os = "none"))]
fn main() {
    use liuli::prelude::*;
    use local_update::*;
    struct Sink {
        w: usize,
        data: Vec<u16>,
    }
    impl DisplaySink for Sink {
        type Error = ();
        fn flush_rect(&mut self, r: Rect, px: &[u16]) -> Result<(), ()> {
            for (y, row) in px.chunks_exact(r.w as usize).take(r.h as usize).enumerate() {
                let i = (r.y as usize + y) * self.w + r.x as usize;
                self.data[i..i + row.len()].copy_from_slice(row)
            }
            Ok(())
        }
        fn finish_frame(&mut self) -> Result<(), ()> {
            Ok(())
        }
    }
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    let oracle = std::env::args().nth(2).as_deref() == Some("oracle");
    std::fs::create_dir_all(&dir).unwrap();
    use std::io::Write;
    let mut geometry = oracle.then(|| std::fs::File::create(dir.join("geometry.csv")).unwrap());
    if let Some(f) = &mut geometry {
        writeln!(f, "width,scale,frame,key,x,y,w,h").unwrap();
    }
    for (w, h, scales) in [(128, 64, 3), (800, 480, 3)] {
        for scale in 0..scales {
            let mut storage = Box::new(Storage::ZERO);
            let mut ui = mount(&mut storage, w, h, scale);
            let mut binding = Binding::new();
            let mut sink = Sink {
                w: w as usize,
                data: vec![0; (w * h) as usize],
            };
            let mut scratch = vec![0; (w * 8) as usize];
            for index in 0..TRACE.len() {
                binding
                    .frame(&mut ui, index, InstantMs(index as u64 * 16))
                    .unwrap();
                if oracle {
                    ui.invalidate_screen().unwrap();
                }
                ui.present(&mut sink, &mut scratch).unwrap();
                if let Some(f) = &mut geometry {
                    use liuli_settings::terminal_keys as k;
                    let tree = ui.active_tree();
                    for key in [
                        k::DASH_TEMP_VAL,
                        k::SET_VAL_BRIGHTNESS,
                        k::SET_SLIDER_BRIGHTNESS,
                    ] {
                        if let Some(slot) = tree.find_slot_by_key(key) {
                            let r = tree.screen_visible_rect(slot);
                            writeln!(
                                f,
                                "{w},{scale},{index},{},{},{},{},{}",
                                key.0, r.x, r.y, r.w, r.h
                            )
                            .unwrap();
                        }
                    }
                }
                let image = if w == 128 {
                    let mut bytes = vec![0; 1024];
                    for (i, &p) in sink.data.iter().enumerate() {
                        if rgb565_to_gray8(u16_to_rgb565(p)).0 >= 48 {
                            let x = i % 128;
                            let y = i / 128;
                            bytes[y / 8 * 128 + x] |= 1 << (y % 8);
                        }
                    }
                    bytes
                } else {
                    sink.data.iter().flat_map(|p| p.to_le_bytes()).collect()
                };
                let path = dir.join(format!("{w}-{scale}-{index}.bin"));
                if oracle {
                    std::fs::write(path, image).unwrap()
                } else {
                    let expected = std::fs::read(&path).unwrap();
                    assert!(expected == image, "pixel mismatch in {path:?}");
                }
            }
        }
    }
}
#[cfg(target_os = "none")]
mod device;
#[cfg(all(target_os = "none", not(oled)))]
#[path = "../../../boards/fk743m2-iit6/src/display.rs"]
mod display;
#[cfg(all(target_os = "none", not(oled)))]
#[path = "../../../boards/fk743m2-iit6/src/hardware.rs"]
mod hardware;
#[cfg(all(target_os = "none", oled))]
const WIDTH: usize = 128;
#[cfg(all(target_os = "none", oled))]
const HEIGHT: usize = 64;
#[cfg(all(target_os = "none", oled))]
const SCREEN: liuli::prelude::Rect = liuli::prelude::Rect::new(0, 0, 128, 64);
#[cfg(all(target_os = "none", oled))]
#[path = "../../../boards/nucleo-u545re-q/src/panel.rs"]
mod panel;
