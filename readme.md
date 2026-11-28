# NES Emulator

An emulator for the Nintendo Entertainment System, written in Rust.

So far it emulates the console's CPU, the Ricoh 2A03 (a MOS 6502 without decimal mode). The CPU is complete and cycle-accurate at the instruction level, and **it passes nestest**, the standard CPU test ROM for NES emulators.

It cannot play games yet. Graphics (PPU), sound (APU), controllers and cartridge mappers are not implemented.

## What works

- All 151 official 6502 opcodes
- The 80 unofficial opcodes that nestest covers (`LAX`, `SAX`, `DCP`, `ISB`, `SLO`, `RLA`, `SRE`, `RRA`, the extra `NOP`s and the duplicate `SBC`)
- Cycle counting, including the extra cycles for page crossings and taken branches
- Hardware quirks such as the `JMP ($xxFF)` page-wrap bug and the break flag only existing on the stack
- A tracer that prints CPU state in the same format as `nestest.log`

## nestest

[nestest](https://www.nesdev.org/wiki/Emulator_tests) by Kevin Horton runs every instruction and checks the result. The reference log, `test/nestest.log`, is the trace of that run on Nintendulator, a known-accurate emulator. It has 8991 lines, one per instruction:

```
C000  4C F5 C5  JMP $C5F5                       A:00 X:00 Y:00 P:24 SP:FD PPU:  0, 21 CYC:7
```

This emulator produces the same 8991 lines. Every address, opcode, operand, register, flag, stack pointer and cycle count matches, and the ROM's own result bytes at `$02` and `$03` both end at `00` (pass).

Two things to know about how that is achieved:

- The `PPU` column is calculated from the CPU cycle count (3 PPU dots per CPU cycle). There is no PPU behind it yet.
- The APU and controller registers (`$4000`-`$4017`) are a stub that reads `$FF` and ignores writes. nestest writes to five of them at the very end.

## Running it

You need [Rust](https://www.rust-lang.org/tools/install). The test ROM and reference log are included in `test/`.

Run the test suite, which includes the full nestest comparison:

```
cargo test
```

Run nestest directly and see the result:

```
cargo run
```

```
all 8991 lines match test/nestest.log
result bytes: $02 = 00 (official), $03 = 00 (unofficial), 00 = pass
full trace written to test/mytrace.log
nestest PASSED
```

`cargo run` also writes the emulator's own trace to `test/mytrace.log`, so you can diff it against `test/nestest.log`. If a line differs, it prints the expected and actual line and the five lines before it.

## Layout

| File | Contents |
|---|---|
| `src/cpu.rs` | Registers, memory, addressing modes and every instruction |
| `src/opcodes.rs` | Opcode table: mnemonic, length, cycle cost, addressing mode |
| `src/trace.rs` | Formats CPU state as a `nestest.log` line |
| `src/nestest.rs` | Runs the ROM against the reference log, and the test that checks it |
| `src/main.rs` | Command-line runner for nestest |

## Next

- Memory bus and cartridge loading (iNES, mapper 0)
- PPU
- Controller input
- APU
