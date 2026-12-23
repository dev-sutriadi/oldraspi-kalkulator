# Old Raspi Calculator

A lightweight native Rust calculator for Alpine Linux on Raspberry Pi 1 (ARMv6).

## Initial experimental build

- Standard arithmetic with mouse and keyboard input.
- Scientific function keys: sin, cos, tan, ln, log and square root.
- Programmer mode displays HEX, OCT and BIN for integer input.
- Recent calculation history.
- Offline operation; no browser, Electron or database.

This is an early test build. Scientific and programmer modes are still basic and need validation on the device.

## Install on Raspberry Pi 1

The release asset is named `rpi-calculator-armv6-musl.tar.gz`.

    apk add libx11
    tar -xzf rpi-calculator-armv6-musl.tar.gz
    chmod +x rpi-calculator-armv6-musl
    ./rpi-calculator-armv6-musl

Run it from a graphical X11 session. The application needs a working `DISPLAY` environment and an X server; it is not a console/TTY calculator.

If the program reports a missing shared library, inspect it with:

    scanelf -n ./rpi-calculator-armv6-musl
    ldd ./rpi-calculator-armv6-musl

## Build locally

    apk add rust cargo build-base linux-headers libx11
    cargo build --release

## Keyboard

- Digits and operators: enter expression
- Enter: calculate
- Backspace: delete
- Escape: quit

## Testing feedback

Please report:
- Whether the window opens.
- Whether mouse and keyboard input work.
- Whether arithmetic and scientific expressions return correct results.
- Output of `ldd` if the application does not start.

A successful CI cross-build is not proof of runtime compatibility. This release is intentionally experimental so it can be tested on real Raspberry Pi 1 hardware.

## License

MIT

## Project responsibilities

See [PROJECT-RESPONSIBILITIES.md](PROJECT-RESPONSIBILITIES.md) for this repository's ownership, work boundaries, release requirements, and hand-off rules within the Raspi + Alpine + Rust App ecosystem.
