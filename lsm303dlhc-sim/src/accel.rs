//! The accelerometer target of the LSM303DLHC.

use crate::elapsed_samples;
use fake_bus::I2cTarget;
use lsm303dlhc_registers::accel::{DEFAULT_DEVICE_ADDRESS, RegisterAddress as Reg};

/// The register address bit that enables auto-increment (datasheet section 5.1.2).
const AUTO_INCREMENT: u8 = 0x80;

/// `CTRL_REG1_A` `LPen`: low-power mode.
const LOW_POWER: u8 = 0x08;

/// `CTRL_REG4_A` `BLE`: the high byte of the output comes first.
const BIG_ENDIAN: u8 = 0x40;

/// `STATUS_REG_A` after a sample: `ZYXDA` and the per-axis data-ready flags.
const DATA_READY: u8 = 0x0F;

/// `STATUS_REG_A` after a sample that overwrote unread data: all overrun and data-ready flags.
const OVERRUN: u8 = 0xFF;

/// Register addresses that accept writes; the source registers and the outputs are read-only.
const WRITABLE: &[Reg] = &[
    Reg::CTRL_REG1_A,
    Reg::CTRL_REG2_A,
    Reg::CTRL_REG3_A,
    Reg::CTRL_REG4_A,
    Reg::CTRL_REG5_A,
    Reg::CTRL_REG6_A,
    Reg::REFERENCE_A,
    Reg::FIFO_CTRL_REG_A,
    Reg::INT1_CFG_A,
    Reg::INT1_THS_A,
    Reg::INT1_DURATION_A,
    Reg::INT2_CFG_A,
    Reg::INT2_THS_A,
    Reg::INT2_DURATION_A,
    Reg::CLICK_CFG_A,
    Reg::CLICK_THS_A,
    Reg::TIME_LIMIT_A,
    Reg::TIME_LATENCY_A,
    Reg::TIME_WINDOW_A,
];

/// A behavioral model of the LSM303DLHC accelerometer.
#[derive(Debug, Clone)]
pub struct AccelModel {
    /// The register file, indexed by the 7-bit register address.
    regs: [u8; 128],
    /// The register address of the next data byte.
    pointer: u8,
    /// `true` until the first byte of a write transfer set the register pointer.
    expect_pointer: bool,
    /// Whether the pointer advances after each data byte.
    auto_increment: bool,
    /// The acceleration seen by the sensor, as the 16-bit output words.
    acceleration: [i16; 3],
    /// Time since the last sample.
    elapsed_us: u32,
}

impl Default for AccelModel {
    fn default() -> Self {
        Self::new()
    }
}

impl AccelModel {
    /// Creates an accelerometer out of power-on reset: powered down, all axes enabled.
    #[must_use]
    pub fn new() -> Self {
        let mut model = Self {
            regs: [0; 128],
            pointer: 0,
            expect_pointer: false,
            auto_increment: false,
            acceleration: [0; 3],
            elapsed_us: 0,
        };

        model.force_register(Reg::CTRL_REG1_A, 0x07);
        model
    }

    /// Reads a register directly, bypassing the bus.
    #[must_use]
    pub fn register(&self, addr: impl Into<u8>) -> u8 {
        *self.byte(addr.into())
    }

    /// Writes a register directly, bypassing the bus and its side effects.
    ///
    /// Use it to inject what a faulty chip or bus could return; any address works, including
    /// read-only registers.
    pub fn force_register(&mut self, addr: impl Into<u8>, value: u8) {
        *self.byte_mut(addr.into()) = value;
    }

    /// Sets the acceleration seen by the sensor, as the 16-bit output words.
    ///
    /// The chip's 12-bit value sits in the upper bits of the word (left-justified). The value
    /// shows in the output registers with the next sample.
    pub fn set_acceleration(&mut self, x: i16, y: i16, z: i16) {
        self.acceleration = [x, y, z];
    }

    /// Advances time by `us` microseconds and samples at the configured output data rate.
    pub fn tick(&mut self, us: u32) {
        let period_us = self.period_us();
        let samples = elapsed_samples(&mut self.elapsed_us, us, period_us);
        // Two samples are enough to set the overrun flags; more change nothing.
        for _ in 0..samples.min(2) {
            self.sample();
        }
    }

    /// The sample period of `CTRL_REG1_A`, or `0` in power-down mode or with a reserved rate.
    fn period_us(&self) -> u32 {
        let ctrl1 = self.register(Reg::CTRL_REG1_A);
        match ctrl1 >> 4 {
            0b0001 => 1_000_000,
            0b0010 => 100_000,
            0b0011 => 40_000,
            0b0100 => 20_000,
            0b0101 => 10_000,
            0b0110 => 5_000,
            0b0111 => 2_500,
            // 1.620 kHz in low-power mode only.
            0b1000 => 617,
            // 5.376 kHz in low-power mode, 1.344 kHz otherwise.
            0b1001 if ctrl1 & LOW_POWER != 0 => 186,
            0b1001 => 744,
            _ => 0,
        }
    }

    /// Takes one sample: writes the outputs in the configured byte order and sets the status.
    fn sample(&mut self) {
        let big_endian = self.register(Reg::CTRL_REG4_A) & BIG_ENDIAN != 0;
        let outputs = [Reg::OUT_X_L_A, Reg::OUT_Y_L_A, Reg::OUT_Z_L_A];
        for (value, output) in self.acceleration.into_iter().zip(outputs) {
            let [first, second] = if big_endian {
                value.to_be_bytes()
            } else {
                value.to_le_bytes()
            };
            let addr = output.addr();
            self.force_register(addr, first);
            self.force_register(addr.wrapping_add(1), second);
        }

        let unread = self.register(Reg::STATUS_REG_A) & DATA_READY != 0;
        let status = if unread { OVERRUN } else { DATA_READY };
        self.force_register(Reg::STATUS_REG_A, status);
    }

    /// Returns the register at `addr`; the address wraps at 7 bits like the register pointer.
    #[expect(
        clippy::indexing_slicing,
        reason = "the register file has 128 bytes and the address is masked to 7 bits"
    )]
    fn byte(&self, addr: u8) -> &u8 {
        &self.regs[usize::from(addr & 0x7F)]
    }

    /// Returns the register at `addr` for writing; the address wraps at 7 bits.
    #[expect(
        clippy::indexing_slicing,
        reason = "the register file has 128 bytes and the address is masked to 7 bits"
    )]
    fn byte_mut(&mut self, addr: u8) -> &mut u8 {
        &mut self.regs[usize::from(addr & 0x7F)]
    }

    /// Advances the register pointer if auto-increment is on.
    fn advance(&mut self) {
        if self.auto_increment {
            self.pointer = self.pointer.wrapping_add(1) & 0x7F;
        }
    }
}

impl I2cTarget for AccelModel {
    fn address(&self) -> u8 {
        DEFAULT_DEVICE_ADDRESS
    }

    fn start(&mut self, is_read: bool) -> bool {
        self.expect_pointer = !is_read;
        true
    }

    /// The first byte sets the register pointer and auto-increment; the following bytes
    /// write registers. Writes to read-only registers are ignored.
    fn write(&mut self, byte: u8) -> bool {
        if self.expect_pointer {
            self.expect_pointer = false;
            self.pointer = byte & !AUTO_INCREMENT;
            self.auto_increment = byte & AUTO_INCREMENT != 0;
            return true;
        }

        if WRITABLE.iter().any(|reg| reg.addr() == self.pointer) {
            self.force_register(self.pointer, byte);
        }

        self.advance();
        true
    }

    /// Reading `OUT_Z_H_A`, the last output register, clears the status flags.
    fn read(&mut self) -> u8 {
        let addr = self.pointer;
        let value = self.register(addr);
        if addr == Reg::OUT_Z_H_A.addr() {
            self.force_register(Reg::STATUS_REG_A, 0);
        }

        self.advance();
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(model: &mut AccelModel, bytes: &[u8]) {
        assert!(model.start(false), "start");
        for &byte in bytes {
            assert!(model.write(byte), "write");
        }
    }

    fn read<const N: usize>(model: &mut AccelModel, reg: u8) -> [u8; N] {
        write(model, &[reg]);
        assert!(model.start(true), "repeated start");
        core::array::from_fn(|_| model.read())
    }

    #[test]
    fn power_down_does_not_sample() {
        let mut model = AccelModel::new();
        model.set_acceleration(1, 2, 3);
        model.tick(10_000_000);
        assert_eq!(read::<6>(&mut model, 0xA8), [0; 6]);
    }

    #[test]
    fn samples_at_the_output_data_rate() {
        let mut model = AccelModel::new();
        model.set_acceleration(0x0102, -2, 0x7FF0);
        // 100 Hz, all axes.
        write(&mut model, &[0x20, 0x57]);
        model.tick(9_999);
        assert_eq!(read::<1>(&mut model, 0x27), [0x00]);
        model.tick(1);
        assert_eq!(read::<1>(&mut model, 0x27), [0x0F]);
        assert_eq!(
            read::<6>(&mut model, 0xA8),
            [0x02, 0x01, 0xFE, 0xFF, 0xF0, 0x7F]
        );
        assert_eq!(read::<1>(&mut model, 0x27), [0x00], "cleared by OUT_Z_H_A");
    }

    #[test]
    fn overrun() {
        let mut model = AccelModel::new();
        write(&mut model, &[0x20, 0x57]);
        model.tick(20_000);
        assert_eq!(read::<1>(&mut model, 0x27), [0xFF]);
    }

    #[test]
    fn big_endian_output() {
        let mut model = AccelModel::new();
        model.set_acceleration(0x0102, 0, 0);
        write(&mut model, &[0x23, 0x40]);
        write(&mut model, &[0x20, 0x57]);
        model.tick(10_000);
        assert_eq!(read::<2>(&mut model, 0xA8), [0x01, 0x02]);
    }

    #[test]
    fn no_auto_increment_without_msb() {
        let mut model = AccelModel::new();
        assert_eq!(read::<2>(&mut model, 0x20), [0x07, 0x07]);
        assert_eq!(read::<2>(&mut model, 0xA0), [0x07, 0x00]);
    }

    #[test]
    fn read_only_registers_ignore_writes() {
        let mut model = AccelModel::new();
        write(&mut model, &[0x27, 0xFF]);
        write(&mut model, &[0xA4, 1, 2, 3]);
        assert_eq!(model.register(Reg::STATUS_REG_A), 0);
        assert_eq!(model.register(Reg::CTRL_REG5_A), 1);
        assert_eq!(model.register(Reg::CTRL_REG6_A), 2);
        assert_eq!(model.register(Reg::REFERENCE_A), 3);
    }

    #[test]
    fn low_power_rate_depends_on_lpen() {
        let mut model = AccelModel::new();
        write(&mut model, &[0x20, 0x97]);
        assert_eq!(model.period_us(), 744);
        write(&mut model, &[0x20, 0x9F]);
        assert_eq!(model.period_us(), 186);
        write(&mut model, &[0x20, 0xA7]);
        assert_eq!(model.period_us(), 0, "reserved");
    }
}
