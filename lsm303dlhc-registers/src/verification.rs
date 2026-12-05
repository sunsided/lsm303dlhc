//! Kani proof harnesses. Built only under `cargo kani`.
//!
//! Each harness takes a free byte (`kani::any()`), so a proof covers every bit pattern.

use crate::ReservedBitPattern;
use crate::accel::{AccelOdr, ControlRegister1A, ControlRegister4A, OutXHighA, OutXLowA};
use crate::mag::{ConfigurationBRegisterM, MagGain};
use crate::prelude::{FromBits, ToBits, TryFromBits};

/// A register without reserved patterns decodes every byte and encodes it back unchanged.
#[kani::proof]
fn infallible_register_round_trips() {
    let bits: u8 = kani::any();

    assert_eq!(
        ControlRegister4A::from_bits(bits).to_bits(),
        bits,
        "decode and encode lose a bit"
    );
}

/// `CTRL_REG1_A` rejects a reserved data rate, and a decoded register never panics in its getter.
#[kani::proof]
fn accel_control_1_decode_is_total() {
    let bits: u8 = kani::any();

    match ControlRegister1A::try_from_bits(bits) {
        Ok(register) => {
            assert_eq!(register.to_bits(), bits, "decode and encode lose a bit");
            assert!(
                AccelOdr::try_from_bits(register.output_data_rate().into_bits()).is_some(),
                "an accepted register holds a reserved data rate"
            );
        }
        Err(error) => assert_eq!(
            error,
            ReservedBitPattern(bits),
            "the error lost the pattern"
        ),
    }
}

/// `CRB_REG_M` rejects a reserved gain, and a decoded register never panics in its getter.
#[kani::proof]
fn mag_configuration_b_decode_is_total() {
    let bits: u8 = kani::any();

    match ConfigurationBRegisterM::try_from_bits(bits) {
        Ok(register) => {
            assert_eq!(register.to_bits(), bits, "decode and encode lose a bit");
            assert!(
                MagGain::try_from_bits(register.gain().into_bits()).is_some(),
                "an accepted register holds a reserved gain"
            );
        }
        Err(error) => assert_eq!(
            error,
            ReservedBitPattern(bits),
            "the error lost the pattern"
        ),
    }
}

/// A low and a high byte combine into the big-endian word, in either order.
#[kani::proof]
fn byte_pair_is_big_endian() {
    let low: u8 = kani::any();
    let high: u8 = kani::any();
    let expected = i16::from_be_bytes([high, low]);

    assert_eq!(
        core::ops::Add::add(OutXLowA::from(low), OutXHighA::from(high)),
        expected,
        "low + high is not big-endian"
    );
    assert_eq!(
        core::ops::Add::add(OutXHighA::from(high), OutXLowA::from(low)),
        expected,
        "high + low is not big-endian"
    );
}
