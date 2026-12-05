# STMicroelectronics LSM303DLHC I²C driver

[![Crates.io][crates-image]][crates-link]
[![Docs][docs-image]][docs-link]
[![Build Status][build-image]][build-link]
![MSRV][msrv-image]
[![EUPL 1.2 licensed][license-eupl-image]][license-eupl-link]
[![Apache 2.0 licensed][license-apache-image]][license-apache-link]
[![MIT licensed][license-mit-image]][license-mit-link]

> A platform-agnostic driver to interface with the LSM303DLHC (accelerometer + compass)

Do note that the sensor is discontinued and that documentation is scarce. Owners of an STM32F3 Discovery
board may still find this crate useful, among others.

## What works

- Reading the accelerometer in I²C blocking mode ([`embedded-hal`] 1.0)
- Reading the compass and temperature sensor I²C blocking mode
- Readings in physical units: acceleration in g, magnetic field in gauss, relative temperature in °C
- Async API on [`embedded-hal-async`] (`async` feature, `asynch::LSM303DLHC`)
- Sharing the bus via [`embedded-hal-bus`] (the driver takes the bus by value; `release()` returns it)
- Direct access to registers via [`lsm303dlhc-registers`] structs and [`hardware-registers`] traits

## Example

```rust
use embedded_hal::i2c::I2c;
use lsm303dlhc_ng::{Error, LSM303DLHC};

/// Reads the acceleration in g, the field in gauss and the temperature relative to the reference.
fn read<I: I2c>(i2c: I) -> Result<(), Error<I::Error>> {
    let mut sensor = LSM303DLHC::new(i2c)?;
    assert!(sensor.identify()?, "not an LSM303DLHC");

    let accel = sensor.accel_g()?;
    let mag = sensor.mag_gauss()?;
    let temperature = sensor.temp_relative_celsius()?;
    let _ = (accel, mag, temperature);
    Ok(())
}
```

## License

Licensed under either of

- European Union Public Licence, Version 1.2, ([LICENSE-EUPL](https://github.com/sunsided/lsm303dlhc/blob/main/LICENSE-EUPL)
  or https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12)
- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/sunsided/lsm303dlhc/blob/main/LICENSE-APACHE) or
  http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](https://github.com/sunsided/lsm303dlhc/blob/main/LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the
work by you, as defined in the Apache-2.0 license, shall be triple licensed as above, without any
additional terms or conditions.

## Code of Conduct

We abide by the [Contributor Covenant][cc] and ask that you do as well.

[crates-image]: https://img.shields.io/crates/v/lsm303dlhc-ng

[crates-link]: https://crates.io/crates/lsm303dlhc-ng

[docs-image]: https://docs.rs/lsm303dlhc-ng/badge.svg

[docs-link]: https://docs.rs/lsm303dlhc-ng/

[build-image]: https://github.com/sunsided/lsm303dlhc/actions/workflows/ci.yml/badge.svg

[build-link]: https://github.com/sunsided/lsm303dlhc/actions/workflows/ci.yml

[msrv-image]: https://img.shields.io/badge/rustc-1.85+-blue.svg

[license-eupl-image]: https://img.shields.io/badge/license-EUPL_1.2-blue.svg

[license-apache-image]: https://img.shields.io/badge/license-Apache_2.0-blue.svg

[license-mit-image]: https://img.shields.io/badge/license-MIT-blue.svg

[license-apache-link]: https://github.com/sunsided/lsm303dlhc/blob/main/LICENSE-APACHE

[license-mit-link]: https://github.com/sunsided/lsm303dlhc/blob/main/LICENSE-MIT

[license-eupl-link]: https://github.com/sunsided/lsm303dlhc/blob/main/LICENSE-EUPL

[cc]: https://contributor-covenant.org

[`lsm303dlhc-registers`]: https://crates.io/crates/lsm303dlhc-registers

[`hardware-registers`]: https://crates.io/crates/hardware-registers

[`embedded-hal`]: https://crates.io/crates/embedded-hal

[`embedded-hal-bus`]: https://crates.io/crates/embedded-hal-bus

[`embedded-hal-async`]: https://crates.io/crates/embedded-hal-async
