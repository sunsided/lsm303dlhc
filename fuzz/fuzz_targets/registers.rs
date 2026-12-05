//! Fuzzes the register decoders with arbitrary bytes.
//!
//! A device, a clone or a corrupted bus can return any byte. Decoding must never panic. A
//! register without reserved patterns must round-trip every byte. A register with reserved
//! patterns must either round-trip the byte, or reject it with that byte in the error.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lsm303dlhc_registers::accel::{
    AccelOdr, ControlRegister1A, ControlRegister4A, FifoControlRegisterA, StatusRegisterA,
};
use lsm303dlhc_registers::mag::{ConfigurationBRegisterM, MagGain, ModeRegisterM, StatusRegisterM};
use lsm303dlhc_registers::prelude::*;
use lsm303dlhc_registers::{ReservedBitPattern, accel, mag};

/// Checks that registers without reserved patterns round-trip `bits` and that every getter holds.
fn check_infallible(bits: u8) {
    assert_eq!(ControlRegister4A::from_bits(bits).to_bits(), bits);
    assert_eq!(StatusRegisterM::from_bits(bits).to_bits(), bits);
    assert_eq!(ModeRegisterM::from_bits(bits).to_bits(), bits);

    let fifo = FifoControlRegisterA::from_bits(bits);
    let _ = (fifo.fifo_mode(), fifo.trigger_on_int2(), fifo.fth());
    let status = StatusRegisterA::from_bits(bits);
    let _ = (status.zyx_overrun(), status.xyz_data_available());
    let control4 = ControlRegister4A::from_bits(bits);
    let _ = control4.full_scale().milli_g_per_lsb();
}

/// Checks that registers with reserved patterns accept or reject `bits` consistently.
fn check_fallible(bits: u8) {
    match ControlRegister1A::try_from_bits(bits) {
        Ok(register) => {
            assert_eq!(register.to_bits(), bits);
            assert!(AccelOdr::try_from_bits(register.output_data_rate().into_bits()).is_some());
        }
        Err(error) => assert_eq!(error, ReservedBitPattern(bits)),
    }

    match ConfigurationBRegisterM::try_from_bits(bits) {
        Ok(register) => {
            assert_eq!(register.to_bits(), bits);
            let gain = register.gain();
            assert!(MagGain::try_from_bits(gain.into_bits()).is_some());
            let _ = (gain.lsb_per_gauss_xy(), gain.lsb_per_gauss_z());
        }
        Err(error) => assert_eq!(error, ReservedBitPattern(bits)),
    }
}

/// Checks that two bytes combine into the big-endian word, in either order.
fn check_pair(low: u8, high: u8) {
    let expected = i16::from_be_bytes([high, low]);
    assert_eq!(
        accel::OutXLowA::from(low) + accel::OutXHighA::from(high),
        expected
    );
    assert_eq!(
        mag::OutZHighM::from(high) + mag::OutZLowM::from(low),
        expected
    );
}

fuzz_target!(|data: &[u8]| {
    for &bits in data {
        check_infallible(bits);
        check_fallible(bits);
    }

    for &[low, high] in data.as_chunks::<2>().0 {
        check_pair(low, high);
    }
});
