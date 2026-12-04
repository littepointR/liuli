//! RISC-V virt fw_cfg MMIO. Expand dirty spans into the packed scanout buffer.
use core::arch::asm;
use core::ptr::{read_volatile, write_volatile};

const FW_CFG: usize = include!(concat!(env!("OUT_DIR"), "/fw-cfg-base.rs"));

fn read<const N: usize>() -> [u8; N] {
    core::array::from_fn(|_| unsafe { read_volatile(FW_CFG as *const u8) })
}

const BPP: usize = if cfg!(feature = "ramfb-xrgb") { 4 } else { 3 };
#[repr(align(4))]
struct Scanout([u8; crate::modes::MAX_PIXELS * BPP]);
static mut SCANOUT: Scanout = Scanout([0; crate::modes::MAX_PIXELS * BPP]);

pub fn write_row(offset: usize, row: &[u16]) {
    let bytes = unsafe { &mut *(&raw mut SCANOUT.0) };
    let destination = &mut bytes[offset * BPP..(offset + row.len()) * BPP];
    for (&word, pixel) in row.iter().zip(destination.chunks_exact_mut(BPP)) {
        let (r, g, b) = (
            (word >> 11) as u8,
            ((word >> 5) & 63) as u8,
            (word & 31) as u8,
        );
        pixel[..3].copy_from_slice(&[b << 3 | b >> 2, g << 2 | g >> 4, r << 3 | r >> 2]);
    }
}

pub fn configure(width: u32, height: u32) {
    let pixels = unsafe { &raw const SCANOUT.0 };
    assert_eq!(width as usize * BPP % 4, 0, "unaligned scanout stride");
    unsafe { write_volatile((FW_CFG + 8) as *mut u16, 0x19u16.to_be()) };
    let count = u32::from_be_bytes(read());
    for _ in 0..count {
        let entry = read::<64>();
        if &entry[8..18] != b"etc/ramfb\0" {
            continue;
        }
        let key = u16::from_be_bytes([entry[4], entry[5]]);
        let address = (pixels as usize as u64).to_be_bytes();
        let mut config = [0u8; 28];
        config[..8].copy_from_slice(&address);
        config[8..12].copy_from_slice(
            &u32::from_le_bytes(*(if BPP == 4 { b"XR24" } else { b"RG24" })).to_be_bytes(),
        );
        config[16..20].copy_from_slice(&width.to_be_bytes());
        config[20..24].copy_from_slice(&height.to_be_bytes());
        config[24..].copy_from_slice(&(width * BPP as u32).to_be_bytes());
        #[repr(C)]
        struct Transfer {
            control: u32,
            length: u32,
            data: u64,
        }
        let mut desc = Transfer {
            control: ((u32::from(key) << 16) | 0x18).to_be(),
            length: 28u32.to_be(),
            data: (config.as_ptr() as usize as u64).to_be(),
        };
        let desc_addr = (&raw mut desc) as usize as u64;
        unsafe {
            asm!("fence iorw, iorw", options(nostack));
            write_volatile(
                (FW_CFG + 16) as *mut u32,
                ((desc_addr >> 32) as u32).to_be(),
            );
            write_volatile((FW_CFG + 20) as *mut u32, (desc_addr as u32).to_be());
            loop {
                let status = u32::from_be(read_volatile(&raw const desc.control));
                assert_eq!(status & 1, 0, "fw_cfg DMA write error");
                if status == 0 {
                    break;
                }
            }
        }
        return;
    }
    panic!("missing fw_cfg etc/ramfb");
}
