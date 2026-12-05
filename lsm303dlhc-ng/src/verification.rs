//! Kani proof harnesses. Built only under `cargo kani`.
//!
//! The driver harnesses run the driver against [`ModelI2c`], a bus whose answers are free
//! (`kani::any()`): every register value, and a bus error on any transfer. A proof therefore
//! covers every device behavior, not one scripted run.

use crate::{Error, LSM303DLHC, Settings, decode_mag, decode_temp, init_sequence};
use embedded_hal::i2c::{ErrorKind, ErrorType, I2c, Operation};
use lsm303dlhc_registers::accel::Sensitivity;
use lsm303dlhc_registers::mag::MagGain;

/// A bus that answers every read with free bytes and may fail any transfer.
struct ModelI2c;

impl ErrorType for ModelI2c {
    type Error = ErrorKind;
}

impl I2c for ModelI2c {
    fn transaction(
        &mut self,
        _address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), ErrorKind> {
        if kani::any() {
            return Err(ErrorKind::Other);
        }

        for operation in operations {
            if let Operation::Read(buffer) = operation {
                for byte in buffer.iter_mut() {
                    *byte = kani::any();
                }
            }
        }

        Ok(())
    }
}

/// The temperature is a 12-bit signed value, whatever the two registers hold.
#[kani::proof]
fn temperature_fits_twelve_bits() {
    let high: u8 = kani::any();
    let low: u8 = kani::any();

    assert!(
        (-2048..=2047).contains(&decode_temp(high, low)),
        "the temperature leaves the 12-bit range"
    );
}

/// The magnetometer burst decodes to the big-endian words, in X, Z, Y register order.
#[kani::proof]
fn mag_burst_is_big_endian_xzy() {
    let bytes: [u8; 6] = kani::any();
    let decoded = decode_mag(bytes);

    assert_eq!(
        decoded.x,
        i16::from_be_bytes([bytes[0], bytes[1]]),
        "X is not the first word"
    );
    assert_eq!(
        decoded.z,
        i16::from_be_bytes([bytes[2], bytes[3]]),
        "Z is not the second word"
    );
    assert_eq!(
        decoded.y,
        i16::from_be_bytes([bytes[4], bytes[5]]),
        "Y is not the third word"
    );
}

/// The accelerometer burst decodes to the words of the byte order that the driver tracks.
#[kani::proof]
fn accel_burst_follows_byte_order() {
    let bytes: [u8; 6] = kani::any();
    let big_endian: bool = kani::any();
    let mut settings = Settings::after_init();
    settings.accel_big_endian = big_endian;
    let decoded = settings.decode_accel(bytes);
    let word = |low: u8, high: u8| {
        if big_endian {
            i16::from_be_bytes([low, high])
        } else {
            i16::from_le_bytes([low, high])
        }
    };

    assert_eq!(
        decoded.x,
        word(bytes[0], bytes[1]),
        "X is not the first word"
    );
    assert_eq!(
        decoded.y,
        word(bytes[2], bytes[3]),
        "Y is not the second word"
    );
    assert_eq!(
        decoded.z,
        word(bytes[4], bytes[5]),
        "Z is not the third word"
    );
}

/// Every full scale and gain converts any reading into a finite number.
#[kani::proof]
fn conversions_are_finite() {
    let scale = match kani::any::<u8>() % 4 {
        0 => Sensitivity::G1,
        1 => Sensitivity::G2,
        2 => Sensitivity::G4,
        _ => Sensitivity::G12,
    };
    let gain = MagGain::try_from_bits(kani::any()).unwrap_or(MagGain::Gauss1_3);
    let mut settings = Settings::after_init();
    settings.accel_scale = scale;
    settings.mag_gain = gain;
    let raw = crate::I16x3 {
        x: kani::any(),
        y: kani::any(),
        z: kani::any(),
    };

    let g = settings.accel_g(raw);
    let gauss = settings.mag_gauss(raw);
    assert!(
        g.x.is_finite() && g.y.is_finite() && g.z.is_finite(),
        "g is not finite"
    );
    assert!(
        gauss.x.is_finite() && gauss.y.is_finite() && gauss.z.is_finite(),
        "gauss is not finite"
    );
}

/// The bring-up and every read return a result on every bus behavior; none panics.
#[kani::proof]
#[kani::unwind(23)]
fn driver_never_panics_on_any_bus() {
    let Ok(mut sensor) = LSM303DLHC::new(ModelI2c) else {
        return;
    };

    let _ = sensor.identify();
    let _ = sensor.accel_g();
    let _ = sensor.mag_gauss();
    let _ = sensor.temp_relative_celsius();
    let _ = sensor.accel_odr(lsm303dlhc_registers::accel::AccelOdr::Hz10);
}

/// The bring-up writes 21 registers.
#[kani::proof]
fn init_sequence_has_a_fixed_length() {
    assert_eq!(init_sequence().len(), 21, "the bring-up changed");
}

/// A failed transfer surfaces as `Error::I2c`, never as another error.
#[kani::proof]
fn bus_failure_is_reported_as_i2c_error() {
    if let Err(error) = LSM303DLHC::new(ModelI2c) {
        assert!(
            matches!(error, Error::I2c(_)),
            "the bring-up reported another error"
        );
    }
}
