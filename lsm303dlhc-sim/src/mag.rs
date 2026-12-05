//! The magnetometer target of the LSM303DLHC, with the temperature sensor.

use crate::elapsed_samples;
use fake_bus::I2cTarget;
use lsm303dlhc_registers::mag::{DEFAULT_DEVICE_ADDRESS, RegisterAddress as Reg};

/// `CRA_REG_M` `TEMP_EN`: the temperature sensor is enabled.
const TEMP_EN: u8 = 0x80;

/// `MR_REG_M` `MD`: continuous conversion.
const CONTINUOUS: u8 = 0b00;

/// `MR_REG_M` `MD`: single conversion.
const SINGLE: u8 = 0b01;

/// `MR_REG_M` `MD`: sleep (`0b10` sleeps as well).
const SLEEP: u8 = 0b11;

/// `SR_REG_M` `DRDY`: a new set of measurements is available.
const DRDY: u8 = 0x01;

/// The sample periods of the `CRA_REG_M` data output rates 0.75 Hz to 220 Hz.
const PERIODS_US: [u32; 8] = [
    1_333_333, 666_667, 333_333, 133_333, 66_667, 33_333, 13_333, 4_545,
];

/// A behavioral model of the LSM303DLHC magnetometer and temperature sensor.
#[derive(Debug, Clone)]
pub struct MagModel {
    /// The register file, indexed by the 7-bit register address.
    regs: [u8; 128],
    /// The register address of the next data byte.
    pointer: u8,
    /// `true` until the first byte of a write transfer set the register pointer.
    expect_pointer: bool,
    /// The magnetic field seen by the sensor, in output LSB, in X, Y, Z order.
    field: [i16; 3],
    /// The temperature, as the 12-bit output value (8 LSB per °C).
    temperature: i16,
    /// Time since the last sample.
    elapsed_us: u32,
}

impl Default for MagModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MagModel {
    /// Creates a magnetometer out of power-on reset: asleep, 15 Hz, ±1.3 gauss.
    #[must_use]
    pub fn new() -> Self {
        let mut model = Self {
            regs: [0; 128],
            pointer: 0,
            expect_pointer: false,
            field: [0; 3],
            temperature: 0,
            elapsed_us: 0,
        };

        for (reg, value) in [
            (Reg::CRA_REG_M, 0x10),
            (Reg::CRB_REG_M, 0x20),
            (Reg::MR_REG_M, SLEEP),
            (Reg::IRA_REG_M, 0x48),
            (Reg::IRB_REG_M, 0x34),
            (Reg::IRC_REG_M, 0x33),
        ] {
            model.force_register(reg, value);
        }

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

    /// Sets the magnetic field seen by the sensor, in output LSB.
    ///
    /// The field shows in the output registers with the next sample.
    pub fn set_field(&mut self, x: i16, y: i16, z: i16) {
        self.field = [x, y, z];
    }

    /// Sets the temperature, as the 12-bit output value (8 LSB per °C, offset unspecified).
    ///
    /// The value shows in the output registers with the next sample, if `TEMP_EN` is set.
    pub fn set_temperature(&mut self, raw: i16) {
        self.temperature = raw;
    }

    /// Advances time by `us` microseconds. In continuous mode, the model samples at the
    /// configured data output rate.
    pub fn tick(&mut self, us: u32) {
        let period_us = if self.mode() == CONTINUOUS {
            self.period_us()
        } else {
            0
        };

        if elapsed_samples(&mut self.elapsed_us, us, period_us) > 0 {
            self.sample();
        }
    }

    /// The `MD` bits of `MR_REG_M`.
    fn mode(&self) -> u8 {
        self.register(Reg::MR_REG_M) & 0b11
    }

    /// The sample period of the data output rate in `CRA_REG_M`.
    fn period_us(&self) -> u32 {
        let rate = usize::from((self.register(Reg::CRA_REG_M) >> 2_u8) & 0b111);
        PERIODS_US.get(rate).copied().unwrap_or(0)
    }

    /// Takes one sample: field in X, Z, Y order, high byte first, then the temperature.
    fn sample(&mut self) {
        let [x, y, z] = self.field;
        let start = Reg::OUT_X_H_M.addr();
        for (offset, value) in (0_u8..).step_by(2).zip([x, z, y]) {
            let [high, low] = value.to_be_bytes();
            let addr = start.wrapping_add(offset);
            self.force_register(addr, high);
            self.force_register(addr.wrapping_add(1), low);
        }

        if self.register(Reg::CRA_REG_M) & TEMP_EN != 0 {
            let [high, low] = self.temperature.wrapping_shl(4).to_be_bytes();
            self.force_register(Reg::TEMP_OUT_H_M, high);
            self.force_register(Reg::TEMP_OUT_L_M, low);
        }

        let status = self.register(Reg::SR_REG_M) | DRDY;
        self.force_register(Reg::SR_REG_M, status);
    }

    /// Writes a register over the bus, with its side effects.
    fn write_register(&mut self, addr: u8, value: u8) {
        if addr > Reg::MR_REG_M.addr() {
            return;
        }

        self.force_register(addr, value);
        if addr == Reg::MR_REG_M.addr() {
            self.elapsed_us = 0;
            if value & 0b11 == SINGLE {
                self.sample();
                self.force_register(Reg::MR_REG_M, (value & !0b11) | SLEEP);
            }
        }
    }

    /// Returns the register at `addr`; the address wraps at 7 bits.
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

    /// Advances the register pointer (datasheet section 5.1.3): from `OUT_Y_L_M` back to
    /// `OUT_X_H_M`, from `IRC_REG_M` and above back to `CRA_REG_M`.
    fn advance(&mut self) {
        self.pointer = match self.pointer {
            0x08 => Reg::OUT_X_H_M.addr(),
            p if p >= Reg::IRC_REG_M.addr() => Reg::CRA_REG_M.addr(),
            p => p.wrapping_add(1),
        };
    }
}

impl I2cTarget for MagModel {
    fn address(&self) -> u8 {
        DEFAULT_DEVICE_ADDRESS
    }

    fn start(&mut self, is_read: bool) -> bool {
        self.expect_pointer = !is_read;
        true
    }

    /// The first byte sets the register pointer; the following bytes write registers.
    /// Writes to read-only registers are ignored.
    fn write(&mut self, byte: u8) -> bool {
        if self.expect_pointer {
            self.expect_pointer = false;
            self.pointer = byte;
            return true;
        }

        self.write_register(self.pointer, byte);
        self.advance();
        true
    }

    /// Reading `OUT_Y_L_M`, the last output register, clears `DRDY`.
    fn read(&mut self) -> u8 {
        let addr = self.pointer;
        let value = self.register(addr);
        if addr == Reg::OUT_Y_L_M.addr() {
            let status = self.register(Reg::SR_REG_M) & !DRDY;
            self.force_register(Reg::SR_REG_M, status);
        }

        self.advance();
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(model: &mut MagModel, bytes: &[u8]) {
        assert!(model.start(false), "start");
        for &byte in bytes {
            assert!(model.write(byte), "write");
        }
    }

    fn read<const N: usize>(model: &mut MagModel, reg: u8) -> [u8; N] {
        write(model, &[reg]);
        assert!(model.start(true), "repeated start");
        core::array::from_fn(|_| model.read())
    }

    #[test]
    fn power_on_state() {
        let mut model = MagModel::new();
        assert_eq!(read::<3>(&mut model, 0x00), [0x10, 0x20, 0x03]);
        assert_eq!(read::<3>(&mut model, 0x0A), [0x48, 0x34, 0x33]);
    }

    #[test]
    fn sleep_does_not_sample() {
        let mut model = MagModel::new();
        model.set_field(1, 2, 3);
        model.tick(10_000_000);
        assert_eq!(read::<6>(&mut model, 0x03), [0; 6]);
    }

    #[test]
    fn continuous_sampling_at_the_data_output_rate() {
        let mut model = MagModel::new();
        model.set_field(0x0102, -2, 0x0304);
        model.set_temperature(-2);
        // Temperature on, 75 Hz, continuous.
        write(&mut model, &[0x00, 0x98, 0x20, 0x00]);
        model.tick(13_332);
        assert_eq!(read::<1>(&mut model, 0x09), [0x00]);
        model.tick(1);
        assert_eq!(read::<1>(&mut model, 0x09), [0x01]);
        assert_eq!(
            read::<6>(&mut model, 0x03),
            [0x01, 0x02, 0x03, 0x04, 0xFF, 0xFE]
        );
        assert_eq!(read::<1>(&mut model, 0x09), [0x00], "cleared by OUT_Y_L_M");
        assert_eq!(read::<1>(&mut model, 0x31), [0xFF]);
        assert_eq!(read::<1>(&mut model, 0x32), [0xE0]);
    }

    #[test]
    fn temperature_needs_temp_en() {
        let mut model = MagModel::new();
        model.set_temperature(100);
        write(&mut model, &[0x02, 0x01]);
        assert_eq!(read::<1>(&mut model, 0x31), [0x00]);
    }

    #[test]
    fn single_conversion_returns_to_sleep() {
        let mut model = MagModel::new();
        model.set_field(1, 2, 3);
        write(&mut model, &[0x02, 0x01]);
        assert_eq!(read::<1>(&mut model, 0x02), [0x03]);
        assert_eq!(read::<6>(&mut model, 0x03), [0, 1, 0, 3, 0, 2]);
    }

    #[test]
    fn pointer_wraps_as_in_the_datasheet() {
        let mut model = MagModel::new();
        model.force_register(Reg::OUT_X_H_M, 0xAA);
        assert_eq!(read::<2>(&mut model, 0x08), [0x00, 0xAA]);
        assert_eq!(read::<2>(&mut model, 0x0C), [0x33, 0x10]);
        assert_eq!(read::<2>(&mut model, 0x31), [0x00, 0x10]);
    }

    #[test]
    fn read_only_registers_ignore_writes() {
        let mut model = MagModel::new();
        write(&mut model, &[0x0A, 0x00]);
        write(&mut model, &[0x09, 0xFF]);
        assert_eq!(model.register(Reg::IRA_REG_M), 0x48);
        assert_eq!(model.register(Reg::SR_REG_M), 0x00);
    }
}
