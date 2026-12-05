//! Property tests: decoding never panics and never loses bits.

use core::ops::Add;
use lsm303dlhc_registers::ReservedBitPattern;
use lsm303dlhc_registers::accel::{self, AccelOdr, ControlRegister1A, ControlRegister4A};
use lsm303dlhc_registers::mag::{self, ConfigurationBRegisterM, MagGain};
use lsm303dlhc_registers::prelude::*;
use proptest::prelude::*;

proptest! {
    /// A register without reserved patterns decodes every byte and encodes it back.
    #[test]
    fn infallible_register_round_trips(bits in any::<u8>()) {
        prop_assert_eq!(ControlRegister4A::from_bits(bits).to_bits(), bits);
        prop_assert_eq!(mag::StatusRegisterM::from_bits(bits).to_bits(), bits);
    }

    /// `CTRL_REG1_A` accepts exactly the data rates of the datasheet, and its getter then holds.
    #[test]
    fn accel_control_1_accepts_exactly_the_valid_rates(bits in any::<u8>()) {
        let decoded = ControlRegister1A::try_from_bits(bits);
        if AccelOdr::try_from_bits(bits.wrapping_shr(4)).is_some() {
            let register = decoded.unwrap();
            prop_assert_eq!(register.to_bits(), bits);
            prop_assert_eq!(register.output_data_rate().into_bits(), bits.wrapping_shr(4));
        } else {
            prop_assert_eq!(decoded, Err(ReservedBitPattern(bits)));
        }
    }

    /// `CRB_REG_M` accepts exactly the gains of the datasheet, and its getter then holds.
    #[test]
    fn mag_configuration_b_accepts_exactly_the_valid_gains(bits in any::<u8>()) {
        let decoded = ConfigurationBRegisterM::try_from_bits(bits);
        if MagGain::try_from_bits(bits.wrapping_shr(5)).is_some() {
            let register = decoded.unwrap();
            prop_assert_eq!(register.to_bits(), bits);
            prop_assert_eq!(register.gain().into_bits(), bits.wrapping_shr(5));
        } else {
            prop_assert_eq!(decoded, Err(ReservedBitPattern(bits)));
        }
    }

    /// A low and a high byte combine into the big-endian signed word, in either order.
    #[test]
    fn byte_pairs_match_big_endian(low in any::<u8>(), high in any::<u8>()) {
        let expected = i16::from_be_bytes([high, low]);
        let (l, h) = (accel::OutXLowA::from(low), accel::OutXHighA::from(high));
        prop_assert_eq!(Add::add(l, h), expected);
        prop_assert_eq!(Add::add(h, l), expected);
    }
}
