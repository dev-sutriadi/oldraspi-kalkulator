# Ruztpi Calculator (`rcalc`)

A lightweight native Rust calculator in the style of Windows NT, for Alpine Linux on Raspberry Pi 1 (ARMv6). It draws with the CPU directly to X11 and supports 16, 24 and 32-bit displays.

![Standard and scientific view](docs/tampilan.png)

## Features

- **Standard view** (Tampilan > Standar): works strictly left to right, like the original. `1 + 2 * 3 =` gives 9.
- **Scientific view** (Tampilan > Ilmiah): operator precedence, parentheses, trigonometry, logarithms, powers, factorial, degrees-minutes-seconds.
- **Hex, Oct and Bin** with 32, 16 or 8-bit words, in the scientific view. Numbers are signed integers in these modes.
- Memory (MC, MR, MS, M+), copy and paste.
- The statistics functions of the original (Sta, Ave, Sum, s, Dat) are not included.

Decimal and digit grouping marks follow the Regional settings of the Ruztpi Control Panel (for example `1.234.567,5`).

## Install on Raspberry Pi 1

With [apkrepo.sutriadi.com](https://apkrepo.sutriadi.com) set up:

    sudo apk update
    sudo apk add rcalc
    rcalc

The package was called `rpi-calculator` before 0.3.0. `sudo apk upgrade` replaces it with `rcalc`.

To run the release archive instead, install the font first:

    sudo apk add font-dejavu
    tar -xzf rcalc-armv6-musl.tar.gz
    ./rcalc-armv6-musl

The program needs a running X server and DejaVu Sans, the shared font of the OldRaspi desktop.

## Build locally

    cargo build --release
    cargo test

The tests need DejaVu Sans (Debian and Ubuntu: `fonts-dejavu-core`).

## Keyboard

| Keys | Action |
|---|---|
| `0`-`9` `.` `+` `-` `*` `/` | Type and calculate; the numeric keypad also works without Num Lock |
| `Enter` or `=` | Equals |
| `Esc`, `Del`, `Backspace` | C, CE, delete the last digit |
| `F9`, `R` | +/-, 1/x |
| `@`, `%` | sqrt and percent (standard); x^2 and Mod (scientific) |
| `Ctrl+C`, `Ctrl+V` | Copy, paste |
| `Ctrl+L` `Ctrl+R` `Ctrl+M` `Ctrl+P` | MC, MR, MS, M+ |
| `F10`, `Alt+S` `Alt+T` `Alt+B` | Open a menu |
| `F1` | About |

Scientific view only:

| Keys | Action |
|---|---|
| `F5` `F6` `F7` `F8` | Hex, Dec, Oct, Bin |
| `F2` `F3` `F4` | Deg, Rad, Grad, or Dword, Word, Byte |
| `S` `O` `T` `N` `L` | sin, cos, tan, ln, log |
| `Y` `#` `!` `P` `M` | x^y, x^3, n!, pi, dms |
| `X` `V` `I` `H` | Exp, F-E, Inv, Hyp |
| `&` `\|` `^` `~` `<` `;` | And, Or, Xor, Not, Lsh, Int |

## License

MIT

## Project responsibilities

See [PROJECT-RESPONSIBILITIES.md](PROJECT-RESPONSIBILITIES.md) for this repository's ownership, work boundaries, release requirements, and hand-off rules within the Raspi + Alpine + Rust App ecosystem.
