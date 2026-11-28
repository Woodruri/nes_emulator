/*
Runs nestest.nes and compares the CPU trace against the reference nestest.log, line by line.

nestest is the standard CPU test ROM for NES emulators. In "automation" mode it starts at $C000
instead of the reset vector and needs no PPU or controller. It exercises every official opcode
and then the unofficial ones, and leaves its verdict in memory at $02 and $03 (00 = pass).
nestest.log is the trace of the same run on a known-accurate emulator (Nintendulator).
*/

use crate::cpu::{Mem, CPU};
use crate::trace;

//automation mode entry point
const NESTEST_START: u16 = 0xC000;

//error codes written by the ROM itself: $02 for official opcodes, $03 for unofficial ones
const OFFICIAL_RESULT_ADDR: u16 = 0x02;
const UNOFFICIAL_RESULT_ADDR: u16 = 0x03;

const INES_HEADER_SIZE: usize = 16;
const PRG_BANK_SIZE: usize = 0x4000;

pub struct Mismatch {
    pub line_number: usize,
    pub expected: String,
    pub got: String,
}

pub struct Report {
    //every line the CPU produced, including the mismatching one if there was one
    pub trace: Vec<String>,
    //number of lines in the reference log
    pub expected_lines: usize,
    //first line that differs from the reference log, if any
    pub mismatch: Option<Mismatch>,
    pub official_result: u8,
    pub unofficial_result: u8,
}

impl Report {
    pub fn passed(&self) -> bool {
        self.mismatch.is_none()
            && self.trace.len() == self.expected_lines
            && self.official_result == 0
            && self.unofficial_result == 0
    }
}

//temporary loader until the bus/cartridge exist: copies the 16KB PRG ROM
//into both $8000 and $C000 (a single 16KB bank is mirrored on real hardware)
fn load_nrom_16k(cpu: &mut CPU, rom: &[u8]) {
    assert!(rom.len() >= INES_HEADER_SIZE && &rom[0..4] == b"NES\x1a", "not an iNES file");
    let prg_banks = rom[4] as usize;
    assert_eq!(prg_banks, 1, "this loader only handles 1 PRG bank (16KB)");

    let prg = &rom[INES_HEADER_SIZE..INES_HEADER_SIZE + PRG_BANK_SIZE];
    for (i, byte) in prg.iter().enumerate() {
        cpu.mem_write(0x8000 + i as u16, *byte);
        cpu.mem_write(0xC000 + i as u16, *byte);
    }
}

//rom = contents of nestest.nes, expected_log = contents of nestest.log.
//stops at the first line that differs, or after the last line of the log
pub fn run(rom: &[u8], expected_log: &str) -> Report {
    let expected: Vec<&str> = expected_log.lines().map(|line| line.trim_end()).collect();

    let mut cpu = CPU::new();
    load_nrom_16k(&mut cpu, rom);
    cpu.reset();
    cpu.program_counter = NESTEST_START;

    let mut trace_lines: Vec<String> = Vec::with_capacity(expected.len());
    let mut mismatch = None;

    for (i, expected_line) in expected.iter().enumerate() {
        //the trace shows the state before the instruction runs
        let line = trace::trace(&cpu);
        let matches = line == *expected_line;
        trace_lines.push(line.clone());

        if !matches {
            mismatch = Some(Mismatch {
                line_number: i + 1,
                expected: expected_line.to_string(),
                got: line,
            });
            break;
        }

        cpu.step();
    }

    Report {
        trace: trace_lines,
        expected_lines: expected.len(),
        mismatch,
        official_result: cpu.mem_read(OFFICIAL_RESULT_ADDR),
        unofficial_result: cpu.mem_read(UNOFFICIAL_RESULT_ADDR),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    const ROM_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/test/nestest.nes");
    const LOG_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/test/nestest.log");

    //the whole reference log: every instruction, register, flag and cycle count must match
    #[test]
    fn test_nestest_trace_matches_reference_log() {
        let rom = std::fs::read(ROM_PATH)
            .unwrap_or_else(|e| panic!("couldn't read {}: {}", ROM_PATH, e));
        let expected_log = std::fs::read_to_string(LOG_PATH)
            .unwrap_or_else(|e| panic!("couldn't read {}: {}", LOG_PATH, e));

        let report = run(&rom, &expected_log);

        if let Some(m) = &report.mismatch {
            panic!(
                "trace differs from nestest.log at line {}\n  expected: {}\n  got:      {}",
                m.line_number, m.expected, m.got
            );
        }

        //guards against comparing against an empty or truncated log
        assert_eq!(report.expected_lines, 8991);
        assert_eq!(report.trace.len(), 8991);

        assert_eq!(report.official_result, 0, "official opcode error code at $02");
        assert_eq!(report.unofficial_result, 0, "unofficial opcode error code at $03");
        assert!(report.passed());
    }
}
