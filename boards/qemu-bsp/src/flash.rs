//! Read a terminal profile from the ISSI serial NOR on SiFive U QSPI0.
//! The UI workload uses JEDEC single-lane SPI commands on this controller.
use core::ptr::{read_volatile, write_volatile};

const SPI: usize = include!(concat!(env!("OUT_DIR"), "/spi-base.rs"));
fn write(reg: usize, value: u32) {
    unsafe { write_volatile((SPI + reg) as *mut u32, value) }
}
fn read(reg: usize) -> u32 {
    unsafe { read_volatile((SPI + reg) as *const u32) }
}

fn byte(value: u8) -> u8 {
    while read(0x48) >> 31 != 0 {}
    write(0x48, u32::from(value));
    loop {
        let value = read(0x4c);
        if value >> 31 == 0 {
            return value as u8;
        }
    }
}

fn command(prefix: &[u8], data: &mut [u8]) {
    write(0x18, 2); // hold CS across opcode, address and data
    for &b in prefix {
        byte(b);
    }
    for b in data {
        *b = byte(0xff);
    }
    write(0x18, 0); // release CS by returning to automatic mode
}

pub fn settings() -> (i16, i16) {
    write(0x60, 0); // direct SPI mode
    write(0, 8);
    write(0x40, 8 << 16); // 8 bits, MSB first, full duplex, single lane
    let mut id = [0; 3];
    command(&[0x9f], &mut id);
    assert_eq!(
        id,
        include!(concat!(env!("OUT_DIR"), "/jedec.rs")),
        "SPI NOR JEDEC ID"
    );
    let mut bytes = [0; 3];
    const ADDRESS: u32 = include!(concat!(env!("OUT_DIR"), "/nor-address.rs"));
    let [_, a, b, c] = ADDRESS.to_be_bytes();
    command(&[0x03, a, b, c], &mut bytes);
    super::io::Output::flash(&[id[0], id[1], id[2], bytes[0], bytes[1], bytes[2]]);
    (
        i16::from_le_bytes([bytes[0], bytes[1]]),
        i16::from(bytes[2]),
    )
}
