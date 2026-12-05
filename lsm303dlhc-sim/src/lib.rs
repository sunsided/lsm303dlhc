//! # STMicroelectronics LSM303DLHC behavioral model
//!
//! A register-level model of the LSM303DLHC, for host tests of the `lsm303dlhc-ng` driver.
//! The chip holds two I²C targets on one bus: the accelerometer ([`AccelModel`], address
//! `0x19`) and the magnetometer with the temperature sensor ([`MagModel`], address `0x1E`).
//! [`Lsm303dlhcModel`] puts both behind one fake I²C bus ([`FakeI2c`]).
//!
//! The model implements:
//!
//! - the I²C protocol of both targets: a register pointer write followed by reads or writes;
//!   the accelerometer auto-increments only with the MSB of the register address set, the
//!   magnetometer always, wrapping as in datasheet section 5.1.3,
//! - the output data rates of both targets, the accelerometer power-down mode and the
//!   magnetometer continuous, single-conversion and sleep modes,
//! - the accelerometer byte order (`BLE`) and the data-ready and overrun flags of
//!   `STATUS_REG_A`, and the magnetometer data-ready flag of `SR_REG_M`,
//! - the temperature sensor, enabled by `TEMP_EN`,
//! - read-only registers that ignore writes, and the identification registers.
//!
//! ## Not modelled
//!
//! Full scale and gain (inputs are in output LSB, so the settings change only the driver's
//! conversion), disabled accelerometer axes, low-power and high-resolution modes, the
//! high-pass filter, the FIFO, the interrupt generators and pins, click detection, `BOOT`,
//! and the magnetometer `LOCK` flag. The configuration bits can be written and read back,
//! but do not change the output.
//!
//! ## Example
//!
//! ```
//! use fake_bus::embedded_hal::i2c::I2c;
//! use lsm303dlhc_sim::Lsm303dlhcModel;
//!
//! let model = Lsm303dlhcModel::new();
//! let mut bus = model.i2c();
//!
//! // Identification registers of the magnetometer.
//! let mut id = [0; 3];
//! bus.write_read(0x1E, &[0x0A], &mut id).unwrap();
//! assert_eq!(id, [0x48, 0x34, 0x33]);
//! ```

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod accel;
mod mag;

pub use accel::AccelModel;
pub use mag::MagModel;

use core::cell::RefCell;
use fake_bus::I2cTarget;

/// An I²C bus with both targets of an [`Lsm303dlhcModel`] attached.
pub type FakeI2c<'a> = fake_bus::FakeI2c<[&'a RefCell<dyn I2cTarget + 'a>; 2]>;

/// A behavioral model of the LSM303DLHC: both I²C targets of the chip.
///
/// The targets live in [`RefCell`]s, so a test can change the inputs or inspect the
/// registers while a driver owns the bus.
#[derive(Debug, Default)]
pub struct Lsm303dlhcModel {
    /// The accelerometer.
    pub accel: RefCell<AccelModel>,
    /// The magnetometer and the temperature sensor.
    pub mag: RefCell<MagModel>,
}

impl Lsm303dlhcModel {
    /// Creates a model freshly out of power-on reset: the accelerometer powered down, the
    /// magnetometer asleep.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a bus that reaches both targets.
    #[must_use]
    pub fn i2c(&self) -> FakeI2c<'_> {
        fake_bus::FakeI2c::new([&self.accel, &self.mag])
    }

    /// Advances the time of both targets by `us` microseconds.
    pub fn tick(&self, us: u32) {
        self.accel.borrow_mut().tick(us);
        self.mag.borrow_mut().tick(us);
    }
}

/// Moves a sample clock on by `us` and returns how many sample periods of `period_us` have
/// elapsed; a period of `0` means "not sampling".
fn elapsed_samples(elapsed_us: &mut u32, us: u32, period_us: u32) -> u32 {
    if period_us == 0 {
        *elapsed_us = 0;
        return 0;
    }

    let total = elapsed_us.saturating_add(us);
    *elapsed_us = total.checked_rem(period_us).unwrap_or(0);
    total.checked_div(period_us).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fake_bus::embedded_hal::i2c::{ErrorKind, I2c, NoAcknowledgeSource};

    #[test]
    fn both_targets_answer_on_one_bus() {
        let model = Lsm303dlhcModel::new();
        let mut bus = model.i2c();
        let mut ctrl1 = [0];
        bus.write_read(0x19, &[0x20], &mut ctrl1).unwrap();
        assert_eq!(ctrl1, [0x07]);

        let mut id = [0; 3];
        bus.write_read(0x1E, &[0x0A], &mut id).unwrap();
        assert_eq!(id, [0x48, 0x34, 0x33]);
    }

    #[test]
    fn unknown_address_nacks() {
        let model = Lsm303dlhcModel::new();
        assert_eq!(
            model.i2c().write(0x1F, &[0x00]),
            Err(ErrorKind::NoAcknowledge(NoAcknowledgeSource::Address))
        );
    }

    #[test]
    fn async_bus() {
        let model = Lsm303dlhcModel::new();
        let mut bus = model.i2c();
        let mut id = [0];
        embassy_futures::block_on(fake_bus::embedded_hal_async::i2c::I2c::write_read(
            &mut bus,
            0x1E,
            &[0x0C],
            &mut id,
        ))
        .unwrap();
        assert_eq!(id, [0x33]);
    }

    #[test]
    fn elapsed_samples_carries_the_remainder() {
        let mut elapsed = 0;
        assert_eq!(elapsed_samples(&mut elapsed, 25, 10), 2);
        assert_eq!(elapsed_samples(&mut elapsed, 5, 10), 1);
        assert_eq!(elapsed, 0);
        assert_eq!(elapsed_samples(&mut elapsed, 7, 0), 0);
    }
}
