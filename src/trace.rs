/*
Produces one line of CPU state in the same format as nestest.log, e.g.
C000  4C F5 C5  JMP $C5F5                       A:00 X:00 Y:00 P:24 SP:FD
Call it before each instruction runs.
The PPU/CYC columns of nestest.log are not produced since timing isn't emulated yet.
*/

use crate::cpu::{AddressingMode, Mem, CPU};
use crate::opcodes;

pub fn trace(cpu: &CPU) -> String {
    let pc = cpu.program_counter;
    let code = cpu.mem_read(pc);
    let opcode = opcodes::OPCODES_MAP
        .get(&code)
        .unwrap_or_else(|| panic!("trace: unknown opcode {:#04x} at {:#06x}", code, pc));

    //raw bytes of the instruction
    let mut hex_dump = vec![code];

    //operand text, e.g. "#$01" or "$0300,X @ 0305 = 00"
    let operand = match opcode.len {
        1 => match code {
            //accumulator mode shifts and rotates
            0x0a | 0x4a | 0x2a | 0x6a => String::from("A"),
            _ => String::new(),
        },

        2 => {
            let arg = cpu.mem_read(pc.wrapping_add(1));
            hex_dump.push(arg);

            match opcode.mode {
                AddressingMode::Immediate => format!("#${:02X}", arg),
                AddressingMode::ZeroPage => {
                    let value = cpu.mem_read(arg as u16);
                    format!("${:02X} = {:02X}", arg, value)
                }
                AddressingMode::ZeroPage_X => {
                    let addr = cpu.get_absolute_address(&opcode.mode, pc.wrapping_add(1));
                    format!("${:02X},X @ {:02X} = {:02X}", arg, addr, cpu.mem_read(addr))
                }
                AddressingMode::ZeroPage_Y => {
                    let addr = cpu.get_absolute_address(&opcode.mode, pc.wrapping_add(1));
                    format!("${:02X},Y @ {:02X} = {:02X}", arg, addr, cpu.mem_read(addr))
                }
                AddressingMode::Indirect_X => {
                    let ptr = arg.wrapping_add(cpu.register_x);
                    let addr = cpu.get_absolute_address(&opcode.mode, pc.wrapping_add(1));
                    format!("(${:02X},X) @ {:02X} = {:04X} = {:02X}", arg, ptr, addr, cpu.mem_read(addr))
                }
                AddressingMode::Indirect_Y => {
                    let lo = cpu.mem_read(arg as u16) as u16;
                    let hi = cpu.mem_read(arg.wrapping_add(1) as u16) as u16;
                    let base = (hi << 8) | lo;
                    let addr = cpu.get_absolute_address(&opcode.mode, pc.wrapping_add(1));
                    format!("(${:02X}),Y = {:04X} @ {:04X} = {:02X}", arg, base, addr, cpu.mem_read(addr))
                }
                //branches: show the target address, not the raw offset
                AddressingMode::NoneAddressing => {
                    let target = pc.wrapping_add(2).wrapping_add((arg as i8) as u16);
                    format!("${:04X}", target)
                }
                _ => panic!("trace: unexpected mode {:?} for 2 byte opcode {:#04x}", opcode.mode, code),
            }
        }

        3 => {
            let lo = cpu.mem_read(pc.wrapping_add(1));
            let hi = cpu.mem_read(pc.wrapping_add(2));
            hex_dump.push(lo);
            hex_dump.push(hi);
            let arg = cpu.mem_read_u16(pc.wrapping_add(1));

            match opcode.mode {
                AddressingMode::Absolute => {
                    //JSR only shows the target, everything else shows the value at the address
                    if code == 0x20 {
                        format!("${:04X}", arg)
                    } else {
                        format!("${:04X} = {:02X}", arg, cpu.mem_read(arg))
                    }
                }
                AddressingMode::Absolute_X => {
                    let addr = cpu.get_absolute_address(&opcode.mode, pc.wrapping_add(1));
                    format!("${:04X},X @ {:04X} = {:02X}", arg, addr, cpu.mem_read(addr))
                }
                AddressingMode::Absolute_Y => {
                    let addr = cpu.get_absolute_address(&opcode.mode, pc.wrapping_add(1));
                    format!("${:04X},Y @ {:04X} = {:02X}", arg, addr, cpu.mem_read(addr))
                }
                AddressingMode::NoneAddressing => {
                    if code == 0x6c {
                        //JMP indirect, including the page boundary bug
                        let target = if arg & 0x00FF == 0x00FF {
                            let lo = cpu.mem_read(arg) as u16;
                            let hi = cpu.mem_read(arg & 0xFF00) as u16;
                            (hi << 8) | lo
                        } else {
                            cpu.mem_read_u16(arg)
                        };
                        format!("(${:04X}) = {:04X}", arg, target)
                    } else {
                        //JMP absolute
                        format!("${:04X}", arg)
                    }
                }
                _ => panic!("trace: unexpected mode {:?} for 3 byte opcode {:#04x}", opcode.mode, code),
            }
        }

        _ => String::new(),
    };

    let hex_str = hex_dump
        .iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<String>>()
        .join(" ");

    //mnemonic is right aligned in 4 chars so unofficial ops can be shown as "*NOP"
    let asm = format!("{:04X}  {:8} {:>4} {}", pc, hex_str, opcode.mnemonic, operand);

    format!(
        "{:47} A:{:02X} X:{:02X} Y:{:02X} P:{:02X} SP:{:02X}",
        asm.trim_end(),
        cpu.register_a,
        cpu.register_x,
        cpu.register_y,
        cpu.status,
        cpu.stack_pointer,
    )
}

#[cfg(test)]
mod test {
    use super::*;

    fn cpu_at(pc: u16, program: &[u8]) -> CPU {
        let mut cpu = CPU::new();
        for (i, byte) in program.iter().enumerate() {
            cpu.mem_write(pc + i as u16, *byte);
        }
        cpu.program_counter = pc;
        cpu
    }

    #[test]
    fn test_format_matches_nestest_log() {
        //first three lines of nestest.log (minus the PPU/CYC columns)
        let cpu = cpu_at(0xC000, &[0x4c, 0xf5, 0xc5]);
        assert_eq!(
            trace(&cpu),
            "C000  4C F5 C5  JMP $C5F5                       A:00 X:00 Y:00 P:24 SP:FD"
        );

        let cpu = cpu_at(0xC5F5, &[0xa2, 0x00]);
        assert_eq!(
            trace(&cpu),
            "C5F5  A2 00     LDX #$00                        A:00 X:00 Y:00 P:24 SP:FD"
        );

        let mut cpu = cpu_at(0xC5F7, &[0x86, 0x00]);
        cpu.status = 0x26;
        assert_eq!(
            trace(&cpu),
            "C5F7  86 00     STX $00 = 00                    A:00 X:00 Y:00 P:26 SP:FD"
        );
    }

    #[test]
    fn test_format_indexed_and_indirect() {
        let mut cpu = cpu_at(0x8000, &[0x9d, 0x00, 0x03]);
        cpu.register_x = 0x05;
        cpu.mem_write(0x0305, 0x42);
        assert_eq!(
            trace(&cpu),
            "8000  9D 00 03  STA $0300,X @ 0305 = 42         A:00 X:05 Y:00 P:24 SP:FD"
        );

        let mut cpu = cpu_at(0x8000, &[0xb1, 0x10]);
        cpu.register_y = 0x03;
        cpu.mem_write_u16(0x10, 0x0400);
        cpu.mem_write(0x0403, 0x77);
        assert_eq!(
            trace(&cpu),
            "8000  B1 10     LDA ($10),Y = 0400 @ 0403 = 77  A:00 X:00 Y:03 P:24 SP:FD"
        );
    }

    #[test]
    fn test_format_branch_shows_target() {
        //BNE -4 from $8004 -> $8002
        let cpu = cpu_at(0x8004, &[0xd0, 0xfc]);
        assert_eq!(
            trace(&cpu),
            "8004  D0 FC     BNE $8002                       A:00 X:00 Y:00 P:24 SP:FD"
        );
    }
}
