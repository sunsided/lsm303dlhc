# STMicroelectronics LSM303DLHC E-Compass Registers

[![Crates.io][crates-image]][crates-link]
[![Docs][docs-image]][docs-link]
[![Build Status][build-image]][build-link]
[![Safety Dance][safety-image]][safety-link]
![MSRV][msrv-image]
[![EUPL 1.2 licensed][license-eupl-image]][license-eupl-link]
[![Apache 2.0 licensed][license-apache-image]][license-apache-link]
[![MIT licensed][license-mit-image]][license-mit-link]

> A typed map of the LSM303DLHC's I²C registers.

Provides functions and named fields to read and modify the sensor registers. For example:

```rust
use lsm303dlhc_registers::accel::{AccelOdr, ControlRegister1A};
use lsm303dlhc_registers::mag::{ConfigurationARegisterM, MagOdr};
use lsm303dlhc_registers::prelude::*;

// Configure the accelerometer to operate at 400 Hz on all three axes.
let accel = ControlRegister1A::new()
    .with_output_data_rate(AccelOdr::Hz400)
    .with_low_power_enable(false)
    .with_x_enable(true)
    .with_y_enable(true)
    .with_z_enable(true);
assert_eq!(accel.to_bits(), 0b0111_0111);

// Enable the temperature sensor and sample the magnetometer at 75 Hz.
let mag = ConfigurationARegisterM::new()
    .with_temp_en(true)
    .with_data_output_rate(MagOdr::Hz75);
assert_eq!(mag.to_bits(), 0b1001_1000);
```

`ControlRegister1A` and `ConfigurationBRegisterM` have reserved bit patterns. Decode raw values
read from the device with `TryFromBits`, which rejects them with `ReservedBitPattern`:

```rust
use lsm303dlhc_registers::accel::ControlRegister1A;
use lsm303dlhc_registers::prelude::*;

let reg = ControlRegister1A::try_from_bits(0x77).unwrap();
assert!(ControlRegister1A::try_from_bits(0xA7).is_err());
```

For use on the STM32F3 Discovery board, see also [`l3gd20-registers`](https://github.com/sunsided/l3gd20-registers).

## Code of Conduct

We abide by the [Contributor Covenant][cc] and ask that you do as well.

## License

Copyright © 2024 Markus Mayer

Triple licensed under your choice of either of:

- European Union Public Licence, Version 1.2, ([LICENSE-EUPL](https://github.com/sunsided/lsm303dlhc-registers/blob/main/LICENSE-EUPL)
  or https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12)
- Apache License, Version 2.0, ([LICENSE-APACHE](https://github.com/sunsided/lsm303dlhc-registers/blob/main/LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](https://github.com/sunsided/lsm303dlhc-registers/blob/main/LICENSE-MIT) or http://opensource.org/licenses/MIT)

This work includes parts of Jorge Aparicio's [lsm303dlhc](https://github.com/japaric/lsm303dlhc) crate,
made available under MIT and Apache 2.0 licenses.


[crates-image]: https://img.shields.io/crates/v/lsm303dlhc-registers

[crates-link]: https://crates.io/crates/lsm303dlhc-registers

[docs-image]: https://docs.rs/lsm303dlhc-registers/badge.svg

[docs-link]: https://docs.rs/lsm303dlhc-registers/

[build-image]: https://github.com/sunsided/lsm303dlhc-registers/actions/workflows/ci.yml/badge.svg

[build-link]: https://github.com/sunsided/lsm303dlhc-registers/actions/workflows/ci.yml

[safety-image]: https://img.shields.io/badge/unsafe-forbidden-success.svg

[safety-link]: https://github.com/rust-secure-code/safety-dance/

[msrv-image]: https://img.shields.io/badge/rustc-1.85+-blue.svg

[license-eupl-image]: https://img.shields.io/badge/license-EUPL_1.2-blue.svg

[license-apache-image]: https://img.shields.io/badge/license-Apache_2.0-blue.svg

[license-mit-image]: https://img.shields.io/badge/license-MIT-blue.svg

[license-apache-link]: https://github.com/sunsided/lsm303dlhc-registers/blob/main/LICENSE-APACHE

[license-mit-link]: https://github.com/sunsided/lsm303dlhc-registers/blob/main/LICENSE-MIT

[license-eupl-link]: https://github.com/sunsided/lsm303dlhc-registers/blob/main/LICENSE-EUPL

[cc]: https://contributor-covenant.org
