//! The two expansion I²C ports on AN385/386/500 expose open-drain SCL and SDA.
use core::ptr::{read_volatile, write_volatile};

const SCL: u32 = 1;
const SDA: u32 = 2;
include!(concat!(env!("OUT_DIR"), "/i2c.rs"));

struct Bus(usize);

impl Bus {
    fn drive(&self, pins: u32, release: bool) {
        let addr = self.0 + if release { 0 } else { 4 };
        unsafe { write_volatile(addr as *mut u32, pins) };
    }

    fn start(&self) {
        self.drive(SDA, true);
        self.drive(SCL, true);
        self.drive(SDA, false);
        self.drive(SCL, false);
    }

    fn stop(&self) {
        self.drive(SDA, false);
        self.drive(SCL, true);
        self.drive(SDA, true);
    }

    fn bit(&self, high: bool) -> bool {
        self.drive(SDA, high);
        self.drive(SCL, true);
        let sample = unsafe { read_volatile(self.0 as *const u32) } & SDA != 0;
        self.drive(SCL, false);
        sample
    }

    fn send(&self, byte: u8) -> bool {
        for bit in (0..8).rev() {
            self.bit(byte & (1 << bit) != 0);
        }
        !self.bit(true)
    }

    fn read(&self, address: u8, pointer: &[u8], dst: &mut [u8]) {
        self.start();
        assert!(
            self.send(address << 1) && pointer.iter().all(|&byte| self.send(byte)),
            "I2C register select"
        );
        self.start();
        assert!(self.send(address << 1 | 1), "I2C read address");
        let count = dst.len();
        for (index, byte) in dst.iter_mut().enumerate() {
            *byte = 0;
            for _ in 0..8 {
                *byte = (*byte << 1) | u8::from(self.bit(true));
            }
            self.bit(index + 1 == count); // NACK the last byte.
        }
        self.stop();
    }
}

pub fn settings() -> (i16, i16) {
    let bus = I2C_PORTS
        .into_iter()
        .map(Bus)
        .find(|bus| {
            bus.start();
            let present = bus.send(THERMOMETER << 1);
            bus.stop();
            present
        })
        .expect("TMP105 missing from expansion bus");
    let mut temperature = [0; 2];
    bus.read(THERMOMETER, &[0], &mut temperature);
    let mut brightness = [0];
    bus.read(EEPROM, &[0, 0], &mut brightness);

    // Persist the exact sensor bytes for independent host readback after STOP.
    bus.start();
    for byte in [EEPROM << 1, 0, 1, temperature[0], temperature[1]] {
        assert!(bus.send(byte), "EEPROM write");
    }
    bus.stop();
    let tenths = i32::from(i16::from_be_bytes(temperature)) * 10 / 256;
    (tenths as i16, i16::from(brightness[0]))
}
