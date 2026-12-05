//! Fuzzes the driver against the chip model, with arbitrary bytes in its registers.
//!
//! The input fills the register files of both I²C targets: a clone, a faulty device or a
//! corrupted bus can return anything. The driver must never panic, must decode the output
//! registers into the documented words, and must either accept or reject a register with a
//! reserved bit pattern, never write it back.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lsm303dlhc_ng::{AccelOdr, Error, I16x3, LSM303DLHC};
use lsm303dlhc_registers::{accel, mag};
use lsm303dlhc_sim::Lsm303dlhcModel;

/// Fills the registers of both targets from `bytes`, first the accelerometer, then the magnetometer.
fn model_with(bytes: &[u8]) -> Lsm303dlhcModel {
    let model = Lsm303dlhcModel::new();
    let (accel, mag) = bytes.split_at(bytes.len().min(128));
    for (addr, &byte) in (0_u8..).zip(accel) {
        model.accel.borrow_mut().force_register(addr, byte);
    }
    for (addr, &byte) in (0_u8..128).zip(mag) {
        model.mag.borrow_mut().force_register(addr, byte);
    }
    model
}

/// Reads six consecutive registers of one target, starting at `start`.
fn six(read: impl Fn(u8) -> u8, start: u8) -> [u8; 6] {
    core::array::from_fn(|i| read(start + u8::try_from(i).unwrap()))
}

/// Checks that the raw readings match the data registers, after the bring-up has run.
fn check_raw(model: &Lsm303dlhcModel) {
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();

    let [xl, xh, yl, yh, zl, zh] = six(
        |addr| model.accel.borrow().register(addr),
        accel::RegisterAddress::OUT_X_L_A.addr(),
    );
    assert_eq!(
        sensor.accel_raw().unwrap(),
        I16x3 {
            x: i16::from_le_bytes([xl, xh]),
            y: i16::from_le_bytes([yl, yh]),
            z: i16::from_le_bytes([zl, zh]),
        }
    );

    let [xh, xl, zh, zl, yh, yl] = six(
        |addr| model.mag.borrow().register(addr),
        mag::RegisterAddress::OUT_X_H_M.addr(),
    );
    assert_eq!(
        sensor.mag_raw().unwrap(),
        I16x3 {
            x: i16::from_be_bytes([xh, xl]),
            y: i16::from_be_bytes([yh, yl]),
            z: i16::from_be_bytes([zh, zl]),
        }
    );

    sensor.accel_g().unwrap();
    sensor.mag_gauss().unwrap();
    sensor.temp_relative_celsius().unwrap();
    sensor.identify().unwrap();
}

/// Checks that a reserved `CTRL_REG1_A` pattern is rejected and never written back.
fn check_reserved(model: &Lsm303dlhcModel, pattern: u8) {
    let ctrl1 = accel::RegisterAddress::CTRL_REG1_A;
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    model.accel.borrow_mut().force_register(ctrl1, pattern);

    let result = sensor.accel_odr(AccelOdr::Hz1);

    if pattern >> 4 > 0b1001 {
        assert!(matches!(result, Err(Error::ReservedBitPattern(_))));
        assert_eq!(model.accel.borrow().register(ctrl1), pattern);
    } else {
        assert!(result.is_ok());
    }
}

fuzz_target!(|bytes: &[u8]| {
    let model = model_with(bytes);
    check_raw(&model);
    check_reserved(&model, bytes.first().copied().unwrap_or(0));
});
