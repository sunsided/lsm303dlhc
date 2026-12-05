# STMicroelectronics LSM303DLHC E-Compass

> Platform-agnostic Rust support for the STMicroelectronics LSM303DLHC accelerometer and
> magnetometer (e-compass).

The sensor is discontinued and its documentation is scarce. Owners of an STM32F3 Discovery
board may still find these crates useful.

| Crate | Description |
|-------|-------------|
| [`lsm303dlhc-registers`](https://github.com/sunsided/lsm303dlhc/tree/main/lsm303dlhc-registers) | A typed map of the LSM303DLHC's I²C registers. |
| [`lsm303dlhc-ng`](https://github.com/sunsided/lsm303dlhc/tree/main/lsm303dlhc-ng) | An `embedded-hal` 1.0 I²C driver (blocking and async). |
| [`lsm303dlhc-sim`](https://github.com/sunsided/lsm303dlhc/tree/main/lsm303dlhc-sim) | A behavioral model of the chip for tests (not published). |

The chip has two I²C targets on one bus: the accelerometer at `0x19` and the magnetometer
with the temperature sensor at `0x1E`. The driver talks to both; the chip model in
`lsm303dlhc-sim` answers for both on a [`fake-bus`](https://crates.io/crates/fake-bus) I²C bus.

See [CONTRIBUTING.md](https://github.com/sunsided/lsm303dlhc/blob/main/CONTRIBUTING.md) for the
setup and the checks (`task ci`).

## Code of Conduct

We abide by the [Contributor Covenant][cc] and ask that you do as well.

## License

Triple licensed under your choice of either of:

- European Union Public Licence, Version 1.2, ([LICENSE-EUPL](https://github.com/sunsided/lsm303dlhc/blob/main/LICENSE-EUPL)
  or https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12)
- Apache License, Version 2.0, ([LICENSE-APACHE](https://github.com/sunsided/lsm303dlhc/blob/main/LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](https://github.com/sunsided/lsm303dlhc/blob/main/LICENSE-MIT) or http://opensource.org/licenses/MIT)

[cc]: https://contributor-covenant.org
