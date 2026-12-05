//! Driver tests against the chip model of the sensor.

use core::cell::RefCell;
use fake_bus::FakeI2c;
use lsm303dlhc_ng::{AccelOdr, Error, I16x3, LSM303DLHC, MagGain, ReservedBitPattern, Sensitivity};
use lsm303dlhc_registers::accel::{self, ControlRegister1A};
use lsm303dlhc_registers::mag;
use lsm303dlhc_sim::{Lsm303dlhcModel, MagModel};

/// Time for at least one sample of both targets after the driver bring-up (400 Hz, 75 Hz).
const ONE_SAMPLE_US: u32 = 20_000;

/// Test: new configures the sensor.
#[test]
fn new_configures_the_sensor() {
    let model = Lsm303dlhcModel::new();
    LSM303DLHC::new(model.i2c()).unwrap();

    let accel = model.accel.borrow();
    assert_eq!(
        accel.register(accel::RegisterAddress::CTRL_REG1_A),
        0x77,
        "CTRL_REG1_A: 400 Hz, XYZ enabled"
    );

    let mag = model.mag.borrow();
    assert_eq!(
        mag.register(mag::RegisterAddress::CRA_REG_M),
        0x98,
        "CRA_REG_M: temperature on, 75 Hz"
    );
    assert_eq!(
        mag.register(mag::RegisterAddress::CRB_REG_M),
        0x20,
        "CRB_REG_M: ±1.3 gauss"
    );
    assert_eq!(
        mag.register(mag::RegisterAddress::MR_REG_M),
        0x00,
        "MR_REG_M: continuous"
    );
}

/// Test: identify.
#[test]
fn identify() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    assert!(sensor.identify().unwrap());

    model
        .mag
        .borrow_mut()
        .force_register(mag::RegisterAddress::IRC_REG_M, 0);
    assert!(!sensor.identify().unwrap());
}

/// Test: accel raw reads the sampled acceleration.
#[test]
fn accel_raw_reads_the_sample() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    model
        .accel
        .borrow_mut()
        .set_acceleration(0x1234, -1, i16::MIN);
    model.tick(ONE_SAMPLE_US);

    assert_eq!(
        sensor.accel_raw().unwrap(),
        I16x3 {
            x: 0x1234,
            y: -1,
            z: i16::MIN
        }
    );
}

/// Test: mag raw reads the sampled field in X, Y, Z order.
#[test]
fn mag_raw_reads_the_sample() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    model.mag.borrow_mut().set_field(0x0102, -2, 0x0304);
    model.tick(ONE_SAMPLE_US);

    assert_eq!(
        sensor.mag_raw().unwrap(),
        I16x3 {
            x: 0x0102,
            y: -2,
            z: 0x0304
        }
    );
}

/// Test: temp raw is 12 bit signed.
#[test]
fn temp_raw_is_12_bit_signed() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    model.mag.borrow_mut().set_temperature(-2);
    model.tick(ONE_SAMPLE_US);

    assert_eq!(sensor.temp_raw().unwrap(), -2);
}

/// Test: configuration setters modify registers.
#[test]
fn configuration_setters_modify_registers() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();

    sensor.accel_odr(AccelOdr::Hz10).unwrap();
    sensor.set_accel_sensitivity(Sensitivity::G4).unwrap();
    sensor.accel_drdy(true).unwrap();

    let accel = model.accel.borrow();
    assert_eq!(accel.register(accel::RegisterAddress::CTRL_REG1_A), 0x27);
    assert_eq!(
        accel.register(accel::RegisterAddress::CTRL_REG4_A),
        0b0010_0000
    );
    assert_eq!(
        accel.register(accel::RegisterAddress::CTRL_REG3_A),
        0b0001_0000
    );
}

/// Test: reserved bit patterns are rejected.
#[test]
fn reserved_bit_patterns_are_rejected() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    let ctrl1 = accel::RegisterAddress::CTRL_REG1_A;
    model.accel.borrow_mut().force_register(ctrl1, 0xA7);

    assert_eq!(
        sensor.read_register::<ControlRegister1A>(),
        Err(Error::ReservedBitPattern(ReservedBitPattern(0xA7)))
    );
    assert!(sensor.accel_odr(AccelOdr::Hz1).is_err());
    assert_eq!(model.accel.borrow().register(ctrl1), 0xA7, "no write-back");
}

/// Test: missing device is an i2c error.
#[test]
fn missing_device_is_an_i2c_error() {
    let mag = RefCell::new(MagModel::new());
    let result = LSM303DLHC::new(FakeI2c::new(&mag));
    assert!(matches!(result, Err(Error::I2c(_))));
}

/// Test: release returns the bus.
#[test]
fn release_returns_the_bus() {
    let model = Lsm303dlhcModel::new();
    let sensor = LSM303DLHC::new(model.i2c()).unwrap();
    let _bus: lsm303dlhc_sim::FakeI2c<'_> = sensor.release();
}

/// Test: i16x3 debug.
#[test]
fn i16x3_debug() {
    let value = I16x3 {
        x: 10,
        y: 20,
        z: 30,
    };
    assert_eq!(format!("{value:?}"), "(10, 20, 30)");
}

/// Asserts that every component is within 1e-4 of the expectation.
fn assert_close(actual: lsm303dlhc_ng::F32x3, expected: [f32; 3]) {
    for (a, e) in [actual.x, actual.y, actual.z].into_iter().zip(expected) {
        assert!((a - e).abs() < 1e-4, "{actual:?} != {expected:?}");
    }
}

/// Test: accel g follows full scale.
#[test]
fn accel_g_follows_full_scale() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    // 1000 LSB (12-bit, left-justified), -1000 LSB, 0.
    model
        .accel
        .borrow_mut()
        .set_acceleration(1000 << 4, -1000 << 4, 0);
    model.tick(ONE_SAMPLE_US);

    assert_close(sensor.accel_g().unwrap(), [1.0, -1.0, 0.0]);

    sensor.set_accel_sensitivity(Sensitivity::G12).unwrap();
    assert_close(sensor.accel_g().unwrap(), [12.0, -12.0, 0.0]);
}

/// Test: accel byte order follows ble.
#[test]
fn accel_byte_order_follows_ble() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    sensor
        .write_register(accel::ControlRegister4A::new().with_big_endian(true))
        .unwrap();
    model
        .accel
        .borrow_mut()
        .set_acceleration(0x1234, 0x0001, -2);
    model.tick(ONE_SAMPLE_US);

    assert_eq!(
        model
            .accel
            .borrow()
            .register(accel::RegisterAddress::OUT_X_L_A),
        0x12,
        "the chip sends the high byte first"
    );
    assert_eq!(
        sensor.accel_raw().unwrap(),
        I16x3 {
            x: 0x1234,
            y: 0x0001,
            z: -2
        }
    );
}

/// Test: mag gauss follows gain.
#[test]
fn mag_gauss_follows_gain() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    // X = 1100, Y = -1100, Z = 980: 1 gauss at ±1.3 gauss.
    model.mag.borrow_mut().set_field(1100, -1100, 980);
    model.tick(ONE_SAMPLE_US);

    assert_close(sensor.mag_gauss().unwrap(), [1.0, -1.0, 1.0]);

    sensor.set_mag_gain(MagGain::Gauss8_1).unwrap();
    assert_eq!(
        model.mag.borrow().register(mag::RegisterAddress::CRB_REG_M),
        0b1110_0000
    );
    assert_close(
        sensor.mag_gauss().unwrap(),
        [1100.0 / 230.0, -1100.0 / 230.0, 980.0 / 205.0],
    );
}

/// Test: temp relative celsius.
#[test]
fn temp_relative_celsius() {
    let model = Lsm303dlhcModel::new();
    let mut sensor = LSM303DLHC::new(model.i2c()).unwrap();
    // -16 LSB: -2 °C.
    model.mag.borrow_mut().set_temperature(-16);
    model.tick(ONE_SAMPLE_US);

    assert_eq!(sensor.temp_relative_celsius().unwrap(), -2.0);
}

/// The async driver against the same model.
#[cfg(feature = "async")]
mod asynch {
    use super::*;
    use embassy_futures::block_on;
    use lsm303dlhc_ng::asynch::LSM303DLHC;

    /// Test: the async driver mirrors the blocking driver.
    #[test]
    fn mirrors_the_blocking_driver() {
        let model = Lsm303dlhcModel::new();
        let mut sensor = block_on(LSM303DLHC::new(model.i2c())).unwrap();
        let ctrl1 = accel::RegisterAddress::CTRL_REG1_A;
        assert_eq!(model.accel.borrow().register(ctrl1), 0x77);
        assert!(block_on(sensor.identify()).unwrap());

        model
            .accel
            .borrow_mut()
            .set_acceleration(1000 << 4, 1000 << 4, 1000 << 4);
        model.mag.borrow_mut().set_field(1100, -1100, 980);
        model.mag.borrow_mut().set_temperature(-16);
        model.tick(ONE_SAMPLE_US);
        block_on(sensor.set_accel_sensitivity(Sensitivity::G2)).unwrap();
        assert_close(block_on(sensor.accel_g()).unwrap(), [2.0, 2.0, 2.0]);
        assert_close(block_on(sensor.mag_gauss()).unwrap(), [1.0, -1.0, 1.0]);
        assert_eq!(block_on(sensor.temp_relative_celsius()).unwrap(), -2.0);

        model.accel.borrow_mut().force_register(ctrl1, 0xA7);
        assert_eq!(
            block_on(sensor.accel_odr(AccelOdr::Hz1)),
            Err(Error::ReservedBitPattern(ReservedBitPattern(0xA7)))
        );

        let _bus = sensor.release();
    }
}
