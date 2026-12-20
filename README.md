# Old Raspi Calculator

A lightweight native Rust calculator for Alpine Linux on Raspberry Pi 1 (ARMv6).

## Features in the initial implementation

- Standard arithmetic with mouse and keyboard input.
- Scientific function keys: sin, cos, tan, ln, log and square root.
- Programmer mode displays HEX, OCT and BIN for integer input.
- Recent calculation history.
- Offline operation; no browser, Electron or database.

## Runtime requirements

- Alpine Linux on 32-bit ARMv6 (Raspberry Pi 1 / ARM1176JZF-S).
- An X11 display server.
- The X11 runtime libraries used by minifb.

The ARM build uses musl. Install the required X11 runtime libraries on Alpine if they are not already present.

## Build locally

    apk add rust cargo build-base linux-headers libx11
    cargo build --release

## GitHub Actions

The workflow runs formatting and tests, then cross-builds the ARMv6 musl binary. Download the workflow artifact, or create a v* tag to publish a GitHub Release.

A successful cross-build does not replace runtime testing on the actual Raspberry Pi 1. Verify window creation, keyboard/mouse input and dynamic library dependencies on the target device.

## Keyboard

- Digits and operators: enter expression
- Enter: calculate
- Backspace: delete
- Escape: quit

## License

MIT
