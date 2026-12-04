//! The firmware and host reference use the same two files in the runner's working directory.
#[cfg(not(target_os = "none"))]
pub use native::*;
#[cfg(target_os = "none")]
pub use target::*;

#[cfg(not(target_os = "none"))]
mod native {
    use std::io::{Read, Write};

    pub fn input(dst: &mut [u8]) -> &str {
        let mut file = std::fs::File::open("input.txt").unwrap();
        let len = usize::try_from(file.metadata().unwrap().len()).unwrap();
        file.read_exact(&mut dst[..len]).unwrap();
        std::str::from_utf8(&dst[..len]).unwrap()
    }

    pub fn dma_log() -> Option<Output> {
        None
    }

    pub struct Output(std::fs::File);

    impl Output {
        pub fn new() -> Self {
            Self(std::fs::File::create("frames.bin").unwrap())
        }

        pub fn vectors() -> Option<Self> {
            None
        }

        pub fn write(&mut self, bytes: &[u8]) {
            self.0.write_all(bytes).unwrap();
        }
    }
}

#[cfg(target_os = "none")]
mod target {
    use core::arch::asm;
    use core::fmt::{self, Write};

    // Arm semihosting ABI for AArch32 M-profile, BKPT 0xAB.
    #[cfg(target_arch = "arm")]
    fn call(op: usize, arg: usize) -> usize {
        let result;
        unsafe {
            asm!("bkpt 0xab", inout("r0") op => result, in("r1") arg, options(nostack));
        }
        result
    }

    #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
    fn call(op: usize, arg: usize) -> usize {
        let result;
        unsafe {
            asm!(
                ".balign 16", ".option push", ".option norvc",
                "slli zero, zero, 31", "ebreak", "srai zero, zero, 7", ".option pop",
                inout("a0") op => result, in("a1") arg, options(nostack)
            );
        }
        result
    }

    fn open(path: &[u8], mode: usize) -> usize {
        let args = [path.as_ptr() as usize, mode, path.len() - 1];
        let handle = call(0x01, args.as_ptr() as usize);
        assert_ne!(handle, usize::MAX, "semihost file open");
        handle
    }

    fn close(handle: usize) {
        assert_eq!(
            call(0x02, &handle as *const _ as usize),
            0,
            "semihost close"
        );
    }

    pub fn input(dst: &mut [u8]) -> &str {
        let handle = open(b"input.txt\0", 1); // rb
        let size = call(0x0c, &handle as *const _ as usize);
        assert!(size <= dst.len(), "trace exceeds input buffer");
        let mut rest = &mut dst[..size];
        while !rest.is_empty() {
            let args = [handle, rest.as_mut_ptr() as usize, rest.len()];
            let unread = call(0x06, args.as_ptr() as usize);
            assert!(unread < rest.len(), "semihost read");
            let consumed = rest.len() - unread;
            rest = &mut rest[consumed..];
        }
        close(handle);
        core::str::from_utf8(&dst[..size]).unwrap()
    }

    pub struct Output(usize);

    #[cfg(target_arch = "arm")]
    pub fn record_cpuid(cpuid: u32) {
        Output(open(b"cpuid.bin\0", 5)).write(&cpuid.to_le_bytes());
    }

    #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
    pub fn record_riscv(misa: u64, vendor: u32, hart: u32) {
        let mut out = Output(open(b"cpuid.bin\0", 5));
        out.write(&misa.to_le_bytes());
        out.write(&vendor.to_le_bytes());
        out.write(&hart.to_le_bytes());
    }

    pub fn dma_log() -> Option<Output> {
        if crate::dma::ENABLED {
            Some(Output(open(b"dma.bin\0", 5)))
        } else {
            None
        }
    }

    impl Output {
        pub fn new() -> Self {
            Self(open(b"frames.bin\0", 5)) // wb
        }

        #[cfg(feature = "spi-flash")]
        pub fn flash(bytes: &[u8]) {
            Output(open(b"flash.bin\0", 5)).write(bytes);
        }

        pub fn vectors() -> Option<Self> {
            if cfg!(qemu_helium) {
                Some(Self(open(b"mve.bin\0", 5)))
            } else {
                None
            }
        }

        #[cfg(feature = "performance")]
        pub fn perf() -> Self {
            Self(open(b"perf.bin\0", 5))
        }

        #[cfg(all(
            feature = "ramfb",
            any(target_arch = "riscv32", target_arch = "riscv64")
        ))]
        pub fn scanout_ready() {
            Output(open(b"ready.bin\0", 5)).write(b"RDY1");
        }

        pub fn rewind(&mut self) {
            let args = [self.0, 0];
            assert_eq!(
                call(0x0a, args.as_ptr() as usize),
                0,
                "rewind live framebuffer"
            );
        }

        pub fn write(&mut self, mut bytes: &[u8]) {
            while !bytes.is_empty() {
                let args = [self.0, bytes.as_ptr() as usize, bytes.len()];
                let unwritten = call(0x05, args.as_ptr() as usize);
                assert!(unwritten < bytes.len(), "semihost write");
                bytes = &bytes[bytes.len() - unwritten..];
            }
        }
    }

    impl Drop for Output {
        fn drop(&mut self) {
            close(self.0);
        }
    }

    pub fn exit(status: usize) -> ! {
        let reason = [0x20026, status]; // ADP_Stopped_ApplicationExit
        call(0x20, reason.as_ptr() as usize);
        loop {
            core::hint::spin_loop()
        }
    }

    struct Console;
    impl Write for Console {
        fn write_str(&mut self, text: &str) -> fmt::Result {
            for byte in text.as_bytes() {
                call(0x03, byte as *const _ as usize);
            }
            Ok(())
        }
    }

    pub fn read_line(dst: &mut [u8]) -> &str {
        for index in 0..dst.len() {
            let byte = u8::try_from(call(0x07, 0)).expect("live console closed");
            if byte == b'\n' {
                return core::str::from_utf8(&dst[..index]).unwrap();
            }
            dst[index] = byte;
        }
        panic!("live command too long")
    }

    pub fn acknowledge(fields: fmt::Arguments<'_>) {
        writeln!(Console, "{fields}").unwrap();
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        let _ = writeln!(Console, "{info}");
        exit(1)
    }
}
