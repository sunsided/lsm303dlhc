//! Property tests: the decoders against `from_*_bytes`, and the settings tracking.

use lsm303dlhc_ng::{I16x3, LSM303DLHC, MagGain, Sensitivity};
use lsm303dlhc_registers::{accel, mag};
use lsm303dlhc_sim::Lsm303dlhcModel;
use proptest::prelude::*;

/// Writes `bytes` to the accelerometer output registers, bypassing the bus.
fn force_accel_output(model: &Lsm303dlhcModel, bytes: [u8; 6]) {
    let start = accel::RegisterAddress::OUT_X_L_A.addr();
    for (addr, byte) in (start..).zip(bytes) {
        model.accel.borrow_mut().force_register(addr, byte);
    }
}

/// Writes `bytes` to the magnetometer output registers, bypassing the bus.
fn force_mag_output(model: &Lsm303dlhcModel, bytes: [u8; 6]) {
    let start = mag::RegisterAddress::OUT_X_H_M.addr();
    for (addr, byte) in (start..).zip(bytes) {
        model.mag.borrow_mut().force_register(addr, byte);
    }
}

proptest! {
    /// The accelerometer burst decodes as little-endian words in X, Y, Z order.
    #[test]
    fn accel_raw_is_little_endian(bytes in any::<[u8; 6]>()) {
        let model = Lsm303dlhcModel::new();
        let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
        force_accel_output(&model, bytes);

        let [xl, xh, yl, yh, zl, zh] = bytes;
        prop_assert_eq!(sensor.accel_raw().unwrap(), I16x3 {
            x: i16::from_le_bytes([xl, xh]),
            y: i16::from_le_bytes([yl, yh]),
            z: i16::from_le_bytes([zl, zh]),
        });
    }

    /// The magnetometer burst decodes as big-endian words in X, Z, Y register order.
    #[test]
    fn mag_raw_is_big_endian_xzy(bytes in any::<[u8; 6]>()) {
        let model = Lsm303dlhcModel::new();
        let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
        force_mag_output(&model, bytes);

        let [xh, xl, zh, zl, yh, yl] = bytes;
        prop_assert_eq!(sensor.mag_raw().unwrap(), I16x3 {
            x: i16::from_be_bytes([xh, xl]),
            y: i16::from_be_bytes([yh, yl]),
            z: i16::from_be_bytes([zh, zl]),
        });
    }

    /// The temperature is the 12-bit signed value in the upper bits of the two registers.
    #[test]
    fn temp_raw_is_twelve_bit(high in any::<u8>(), low in any::<u8>()) {
        let model = Lsm303dlhcModel::new();
        let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
        {
            let mut mag = model.mag.borrow_mut();
            mag.force_register(mag::RegisterAddress::TEMP_OUT_H_M, high);
            mag.force_register(mag::RegisterAddress::TEMP_OUT_L_M, low);
        }

        let raw = sensor.temp_raw().unwrap();
        prop_assert_eq!(raw, i16::from_be_bytes([high, low]).wrapping_shr(4));
        prop_assert!((-2048..=2047).contains(&raw));
    }

    /// Whatever the range and the bytes, the conversions to physical units stay finite and
    /// within the full scale of the sensor.
    #[test]
    fn physical_units_are_bounded(
        scale in prop_oneof![
            Just(Sensitivity::G1), Just(Sensitivity::G2), Just(Sensitivity::G4), Just(Sensitivity::G12)
        ],
        gain in prop_oneof![Just(MagGain::Gauss1_3), Just(MagGain::Gauss8_1)],
        accel in any::<[u8; 6]>(),
        mag in any::<[u8; 6]>(),
    ) {
        let model = Lsm303dlhcModel::new();
        let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
        force_accel_output(&model, accel);
        force_mag_output(&model, mag);
        sensor.set_accel_sensitivity(scale).unwrap();
        sensor.set_mag_gain(gain).unwrap();

        let g = sensor.accel_g().unwrap();
        let limit = 2048.0 * scale.milli_g_per_lsb() / 1000.0;
        for value in [g.x, g.y, g.z] {
            prop_assert!(value.abs() <= limit);
        }

        let gauss = sensor.mag_gauss().unwrap();
        for value in [gauss.x, gauss.y, gauss.z] {
            prop_assert!(value.is_finite());
        }
    }

    /// Whatever the byte order, the driver reads back the acceleration the chip sampled.
    #[test]
    fn accel_round_trips_through_the_chip(
        big_endian in any::<bool>(),
        [x, y, z] in any::<[i16; 3]>(),
    ) {
        let model = Lsm303dlhcModel::new();
        let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
        sensor
            .write_register(accel::ControlRegister4A::new().with_big_endian(big_endian))
            .unwrap();
        model.accel.borrow_mut().set_acceleration(x, y, z);
        model.tick(2_500);

        prop_assert_eq!(sensor.accel_raw().unwrap(), I16x3 { x, y, z });
    }
}
