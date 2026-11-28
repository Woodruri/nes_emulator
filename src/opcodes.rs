use crate::cpu::AddressingMode;
use std::collections::HashMap;
use lazy_static::lazy_static;


pub struct OpCode {
    pub code: u8,
    pub mnemonic: &'static str,
    pub len: u8,
    pub cycles: u8,
    pub mode: AddressingMode,
    //true for read instructions that take 1 extra cycle when indexing crosses a page
    pub page_cross_penalty: bool,
}

impl OpCode {
    fn new(code: u8, mnemonic: &'static str, len: u8, cycles: u8, mode: AddressingMode) -> Self {
        OpCode {
            code: code,
            mnemonic: mnemonic,
            len: len,
            cycles: cycles,
            mode: mode,
            page_cross_penalty: false,
        }
    }

    //same as new, for the opcodes that cost +1 cycle if a page is crossed
    fn page(code: u8, mnemonic: &'static str, len: u8, cycles: u8, mode: AddressingMode) -> Self {
        OpCode {
            page_cross_penalty: true,
            ..OpCode::new(code, mnemonic, len, cycles, mode)
        }
    }
}

//unofficial mnemonics start with '*', the same way nestest.log prints them
pub const OFFICIAL_OPCODE_COUNT: usize = 151;
pub const UNOFFICIAL_OPCODE_COUNT: usize = 80;

/*
All 151 official 6502 opcodes, followed by the 80 unofficial ones that behave predictably.
len = total bytes (opcode + operands), so the CPU advances the PC by len - 1 after reading the opcode.
cycles = base cost. Branches and page crossings add to it at run time.
NoneAddressing is used for implied ops, accumulator-mode shifts, branches and JMP, which the CPU handles directly.
*/
lazy_static! {
    pub static ref CPU_OP_CODES: Vec<OpCode> = vec![

        //========================= BRK/NOP ===================================
        OpCode::new(0x00, "BRK", 1, 7, AddressingMode::NoneAddressing),
        OpCode::new(0xea, "NOP", 1, 2, AddressingMode::NoneAddressing),


        //========================= ARITHMETIC ===================================
        //Add with carry
        OpCode::new(0x69, "ADC", 2, 2, AddressingMode::Immediate),
        OpCode::new(0x65, "ADC", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x75, "ADC", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x6d, "ADC", 3, 4, AddressingMode::Absolute),
        OpCode::page(0x7d, "ADC", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0x79, "ADC", 3, 4, AddressingMode::Absolute_Y), //+1 if page crossed
        OpCode::new(0x61, "ADC", 2, 6, AddressingMode::Indirect_X),
        OpCode::page(0x71, "ADC", 2, 5, AddressingMode::Indirect_Y), //+1 if page crossed

        //Subtract with carry
        OpCode::new(0xe9, "SBC", 2, 2, AddressingMode::Immediate),
        OpCode::new(0xe5, "SBC", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0xf5, "SBC", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0xed, "SBC", 3, 4, AddressingMode::Absolute),
        OpCode::page(0xfd, "SBC", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0xf9, "SBC", 3, 4, AddressingMode::Absolute_Y), //+1 if page crossed
        OpCode::new(0xe1, "SBC", 2, 6, AddressingMode::Indirect_X),
        OpCode::page(0xf1, "SBC", 2, 5, AddressingMode::Indirect_Y), //+1 if page crossed

        //Decrement memory
        OpCode::new(0xc6, "DEC", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0xd6, "DEC", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0xce, "DEC", 3, 6, AddressingMode::Absolute),
        OpCode::new(0xde, "DEC", 3, 7, AddressingMode::Absolute_X),

        //Decrement X
        OpCode::new(0xca, "DEX", 1, 2, AddressingMode::NoneAddressing),

        //Decrement Y
        OpCode::new(0x88, "DEY", 1, 2, AddressingMode::NoneAddressing),

        //Increment memory
        OpCode::new(0xe6, "INC", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0xf6, "INC", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0xee, "INC", 3, 6, AddressingMode::Absolute),
        OpCode::new(0xfe, "INC", 3, 7, AddressingMode::Absolute_X),

        //Increment X
        OpCode::new(0xe8, "INX", 1, 2, AddressingMode::NoneAddressing),

        //Increment Y
        OpCode::new(0xc8, "INY", 1, 2, AddressingMode::NoneAddressing),

        //========================= LOGICAL ARITHMETIC ===================================
        //Logical AND
        OpCode::new(0x29, "AND", 2, 2, AddressingMode::Immediate),
        OpCode::new(0x25, "AND", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x35, "AND", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x2d, "AND", 3, 4, AddressingMode::Absolute),
        OpCode::page(0x3d, "AND", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0x39, "AND", 3, 4, AddressingMode::Absolute_Y), //+1 if page crossed
        OpCode::new(0x21, "AND", 2, 6, AddressingMode::Indirect_X),
        OpCode::page(0x31, "AND", 2, 5, AddressingMode::Indirect_Y), //+1 if page crossed

        //XOR
        OpCode::new(0x49, "EOR", 2, 2, AddressingMode::Immediate),
        OpCode::new(0x45, "EOR", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x55, "EOR", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x4d, "EOR", 3, 4, AddressingMode::Absolute),
        OpCode::page(0x5d, "EOR", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0x59, "EOR", 3, 4, AddressingMode::Absolute_Y), //+1 if page crossed
        OpCode::new(0x41, "EOR", 2, 6, AddressingMode::Indirect_X),
        OpCode::page(0x51, "EOR", 2, 5, AddressingMode::Indirect_Y), //+1 if page crossed

        //Logical inclusive OR
        OpCode::new(0x09, "ORA", 2, 2, AddressingMode::Immediate),
        OpCode::new(0x05, "ORA", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x15, "ORA", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x0d, "ORA", 3, 4, AddressingMode::Absolute),
        OpCode::page(0x1d, "ORA", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0x19, "ORA", 3, 4, AddressingMode::Absolute_Y), //+1 if page crossed
        OpCode::new(0x01, "ORA", 2, 6, AddressingMode::Indirect_X),
        OpCode::page(0x11, "ORA", 2, 5, AddressingMode::Indirect_Y), //+1 if page crossed

        //========================= BRANCH ===================================
        //Branch if Carry clear
        OpCode::new(0x90, "BCC", 2, 2, AddressingMode::NoneAddressing),
        //Branch if Carry set
        OpCode::new(0xb0, "BCS", 2, 2, AddressingMode::NoneAddressing),
        //Branch if Equal
        OpCode::new(0xf0, "BEQ", 2, 2, AddressingMode::NoneAddressing),
        //Branch if Minus
        OpCode::new(0x30, "BMI", 2, 2, AddressingMode::NoneAddressing),
        //Branch if Not Equal
        OpCode::new(0xd0, "BNE", 2, 2, AddressingMode::NoneAddressing),
        //Branch if Positive
        OpCode::new(0x10, "BPL", 2, 2, AddressingMode::NoneAddressing),
        //Branch if Overflow clear
        OpCode::new(0x50, "BVC", 2, 2, AddressingMode::NoneAddressing),
        //Branch if Overflow set
        OpCode::new(0x70, "BVS", 2, 2, AddressingMode::NoneAddressing),
        //+1 if branch succeeds, +2 if to new page for all of the above

        //Jump
        OpCode::new(0x4c, "JMP", 3, 3, AddressingMode::NoneAddressing), //Acts as absolute addressing mode
        OpCode::new(0x6c, "JMP", 3, 5, AddressingMode::NoneAddressing), //Indirect, with the page boundary bug

        //Jump to subroutine
        OpCode::new(0x20, "JSR", 3, 6, AddressingMode::Absolute),

        //Return from subroutine
        OpCode::new(0x60, "RTS", 1, 6, AddressingMode::NoneAddressing),

        //Return from interrupt
        OpCode::new(0x40, "RTI", 1, 6, AddressingMode::NoneAddressing),

        //========================= SHIFTS ===================================
        //Arithmetic shift left
        OpCode::new(0x0a, "ASL", 1, 2, AddressingMode::NoneAddressing), //accumulator
        OpCode::new(0x06, "ASL", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0x16, "ASL", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0x0e, "ASL", 3, 6, AddressingMode::Absolute),
        OpCode::new(0x1e, "ASL", 3, 7, AddressingMode::Absolute_X),

        //Logical shift right
        OpCode::new(0x4a, "LSR", 1, 2, AddressingMode::NoneAddressing), //accumulator
        OpCode::new(0x46, "LSR", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0x56, "LSR", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0x4e, "LSR", 3, 6, AddressingMode::Absolute),
        OpCode::new(0x5e, "LSR", 3, 7, AddressingMode::Absolute_X),

        //Rotate left
        OpCode::new(0x2a, "ROL", 1, 2, AddressingMode::NoneAddressing), //accumulator
        OpCode::new(0x26, "ROL", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0x36, "ROL", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0x2e, "ROL", 3, 6, AddressingMode::Absolute),
        OpCode::new(0x3e, "ROL", 3, 7, AddressingMode::Absolute_X),

        //Rotate right
        OpCode::new(0x6a, "ROR", 1, 2, AddressingMode::NoneAddressing), //accumulator
        OpCode::new(0x66, "ROR", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0x76, "ROR", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0x6e, "ROR", 3, 6, AddressingMode::Absolute),
        OpCode::new(0x7e, "ROR", 3, 7, AddressingMode::Absolute_X),

        //========================= COMPARES ===================================
        //Compare
        OpCode::new(0xc9, "CMP", 2, 2, AddressingMode::Immediate),
        OpCode::new(0xc5, "CMP", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0xd5, "CMP", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0xcd, "CMP", 3, 4, AddressingMode::Absolute),
        OpCode::page(0xdd, "CMP", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0xd9, "CMP", 3, 4, AddressingMode::Absolute_Y), //+1 if page crossed
        OpCode::new(0xc1, "CMP", 2, 6, AddressingMode::Indirect_X),
        OpCode::page(0xd1, "CMP", 2, 5, AddressingMode::Indirect_Y), //+1 if page crossed

        //Compare x
        OpCode::new(0xe0, "CPX", 2, 2, AddressingMode::Immediate),
        OpCode::new(0xe4, "CPX", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0xec, "CPX", 3, 4, AddressingMode::Absolute),

        //Compare y
        OpCode::new(0xc0, "CPY", 2, 2, AddressingMode::Immediate),
        OpCode::new(0xc4, "CPY", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0xcc, "CPY", 3, 4, AddressingMode::Absolute),

        //========================= STORES & LOADS ===================================
        //Load Accumulator
        OpCode::new(0xa9, "LDA", 2, 2, AddressingMode::Immediate),
        OpCode::new(0xa5, "LDA", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0xb5, "LDA", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0xad, "LDA", 3, 4, AddressingMode::Absolute),
        OpCode::page(0xbd, "LDA", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0xb9, "LDA", 3, 4, AddressingMode::Absolute_Y), //+1 if page crossed
        OpCode::new(0xa1, "LDA", 2, 6, AddressingMode::Indirect_X),
        OpCode::page(0xb1, "LDA", 2, 5, AddressingMode::Indirect_Y), //+1 if page crossed

        //Load X
        OpCode::new(0xa2, "LDX", 2, 2, AddressingMode::Immediate),
        OpCode::new(0xa6, "LDX", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0xb6, "LDX", 2, 4, AddressingMode::ZeroPage_Y),
        OpCode::new(0xae, "LDX", 3, 4, AddressingMode::Absolute),
        OpCode::page(0xbe, "LDX", 3, 4, AddressingMode::Absolute_Y), //+1 if page crossed

        //Load Y
        OpCode::new(0xa0, "LDY", 2, 2, AddressingMode::Immediate),
        OpCode::new(0xa4, "LDY", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0xb4, "LDY", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0xac, "LDY", 3, 4, AddressingMode::Absolute),
        OpCode::page(0xbc, "LDY", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed

        //Store Accumulator
        OpCode::new(0x85, "STA", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x95, "STA", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x8d, "STA", 3, 4, AddressingMode::Absolute),
        OpCode::new(0x9d, "STA", 3, 5, AddressingMode::Absolute_X),
        OpCode::new(0x99, "STA", 3, 5, AddressingMode::Absolute_Y),
        OpCode::new(0x81, "STA", 2, 6, AddressingMode::Indirect_X),
        OpCode::new(0x91, "STA", 2, 6, AddressingMode::Indirect_Y),

        //Store X
        OpCode::new(0x86, "STX", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x96, "STX", 2, 4, AddressingMode::ZeroPage_Y),
        OpCode::new(0x8e, "STX", 3, 4, AddressingMode::Absolute),

        //Store Y
        OpCode::new(0x84, "STY", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x94, "STY", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x8c, "STY", 3, 4, AddressingMode::Absolute),

        //========================= FLAGS ===================================

        //Bit test
        OpCode::new(0x24, "BIT", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x2c, "BIT", 3, 4, AddressingMode::Absolute),

        //Clear Carry flag
        OpCode::new(0x18, "CLC", 1, 2, AddressingMode::NoneAddressing),
        //Clear Decimal mode
        OpCode::new(0xd8, "CLD", 1, 2, AddressingMode::NoneAddressing),
        //Clear Interrupt disable
        OpCode::new(0x58, "CLI", 1, 2, AddressingMode::NoneAddressing),
        //Clear Overflow flag
        OpCode::new(0xb8, "CLV", 1, 2, AddressingMode::NoneAddressing),

        //Set Carry flag
        OpCode::new(0x38, "SEC", 1, 2, AddressingMode::NoneAddressing),
        //Set Decimal mode
        OpCode::new(0xf8, "SED", 1, 2, AddressingMode::NoneAddressing),
        //Set Interrupt disable
        OpCode::new(0x78, "SEI", 1, 2, AddressingMode::NoneAddressing),

        //========================= STACK ===================================
        //Push accumulator
        OpCode::new(0x48, "PHA", 1, 3, AddressingMode::NoneAddressing),
        //Push processor status
        OpCode::new(0x08, "PHP", 1, 3, AddressingMode::NoneAddressing),
        //Pull accumulator
        OpCode::new(0x68, "PLA", 1, 4, AddressingMode::NoneAddressing),
        //Pull processor status
        OpCode::new(0x28, "PLP", 1, 4, AddressingMode::NoneAddressing),

        //========================= TRANSFERS ===================================
        //Transfer accumulator to x
        OpCode::new(0xaa, "TAX", 1, 2, AddressingMode::NoneAddressing),
        //Transfer accumulator to y
        OpCode::new(0xa8, "TAY", 1, 2, AddressingMode::NoneAddressing),
        //Transfer stack pointer to x
        OpCode::new(0xba, "TSX", 1, 2, AddressingMode::NoneAddressing),
        //Transfer x to accumulator
        OpCode::new(0x8a, "TXA", 1, 2, AddressingMode::NoneAddressing),
        //Transfer x to stack pointer
        OpCode::new(0x9a, "TXS", 1, 2, AddressingMode::NoneAddressing),
        //Transfer y to accumulator
        OpCode::new(0x98, "TYA", 1, 2, AddressingMode::NoneAddressing),

        //========================= UNOFFICIAL ===================================
        //NOPs of every size. the ones with an operand still read it, so they cost the same as a load
        OpCode::new(0x1a, "*NOP", 1, 2, AddressingMode::NoneAddressing),
        OpCode::new(0x3a, "*NOP", 1, 2, AddressingMode::NoneAddressing),
        OpCode::new(0x5a, "*NOP", 1, 2, AddressingMode::NoneAddressing),
        OpCode::new(0x7a, "*NOP", 1, 2, AddressingMode::NoneAddressing),
        OpCode::new(0xda, "*NOP", 1, 2, AddressingMode::NoneAddressing),
        OpCode::new(0xfa, "*NOP", 1, 2, AddressingMode::NoneAddressing),
        OpCode::new(0x80, "*NOP", 2, 2, AddressingMode::Immediate),
        OpCode::new(0x82, "*NOP", 2, 2, AddressingMode::Immediate),
        OpCode::new(0x89, "*NOP", 2, 2, AddressingMode::Immediate),
        OpCode::new(0xc2, "*NOP", 2, 2, AddressingMode::Immediate),
        OpCode::new(0xe2, "*NOP", 2, 2, AddressingMode::Immediate),
        OpCode::new(0x04, "*NOP", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x44, "*NOP", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x64, "*NOP", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x14, "*NOP", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x34, "*NOP", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x54, "*NOP", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x74, "*NOP", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0xd4, "*NOP", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0xf4, "*NOP", 2, 4, AddressingMode::ZeroPage_X),
        OpCode::new(0x0c, "*NOP", 3, 4, AddressingMode::Absolute),
        OpCode::page(0x1c, "*NOP", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0x3c, "*NOP", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0x5c, "*NOP", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0x7c, "*NOP", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0xdc, "*NOP", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed
        OpCode::page(0xfc, "*NOP", 3, 4, AddressingMode::Absolute_X), //+1 if page crossed

        //Load A and X
        OpCode::new(0xa7, "*LAX", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0xb7, "*LAX", 2, 4, AddressingMode::ZeroPage_Y),
        OpCode::new(0xaf, "*LAX", 3, 4, AddressingMode::Absolute),
        OpCode::page(0xbf, "*LAX", 3, 4, AddressingMode::Absolute_Y), //+1 if page crossed
        OpCode::new(0xa3, "*LAX", 2, 6, AddressingMode::Indirect_X),
        OpCode::page(0xb3, "*LAX", 2, 5, AddressingMode::Indirect_Y), //+1 if page crossed

        //Store A & X
        OpCode::new(0x87, "*SAX", 2, 3, AddressingMode::ZeroPage),
        OpCode::new(0x97, "*SAX", 2, 4, AddressingMode::ZeroPage_Y),
        OpCode::new(0x8f, "*SAX", 3, 4, AddressingMode::Absolute),
        OpCode::new(0x83, "*SAX", 2, 6, AddressingMode::Indirect_X),

        //Duplicate of SBC immediate
        OpCode::new(0xeb, "*SBC", 2, 2, AddressingMode::Immediate),

        //Decrement memory then compare
        OpCode::new(0xc7, "*DCP", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0xd7, "*DCP", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0xcf, "*DCP", 3, 6, AddressingMode::Absolute),
        OpCode::new(0xdf, "*DCP", 3, 7, AddressingMode::Absolute_X),
        OpCode::new(0xdb, "*DCP", 3, 7, AddressingMode::Absolute_Y),
        OpCode::new(0xc3, "*DCP", 2, 8, AddressingMode::Indirect_X),
        OpCode::new(0xd3, "*DCP", 2, 8, AddressingMode::Indirect_Y),

        //Increment memory then subtract with carry
        OpCode::new(0xe7, "*ISB", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0xf7, "*ISB", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0xef, "*ISB", 3, 6, AddressingMode::Absolute),
        OpCode::new(0xff, "*ISB", 3, 7, AddressingMode::Absolute_X),
        OpCode::new(0xfb, "*ISB", 3, 7, AddressingMode::Absolute_Y),
        OpCode::new(0xe3, "*ISB", 2, 8, AddressingMode::Indirect_X),
        OpCode::new(0xf3, "*ISB", 2, 8, AddressingMode::Indirect_Y),

        //Shift left then OR
        OpCode::new(0x07, "*SLO", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0x17, "*SLO", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0x0f, "*SLO", 3, 6, AddressingMode::Absolute),
        OpCode::new(0x1f, "*SLO", 3, 7, AddressingMode::Absolute_X),
        OpCode::new(0x1b, "*SLO", 3, 7, AddressingMode::Absolute_Y),
        OpCode::new(0x03, "*SLO", 2, 8, AddressingMode::Indirect_X),
        OpCode::new(0x13, "*SLO", 2, 8, AddressingMode::Indirect_Y),

        //Rotate left then AND
        OpCode::new(0x27, "*RLA", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0x37, "*RLA", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0x2f, "*RLA", 3, 6, AddressingMode::Absolute),
        OpCode::new(0x3f, "*RLA", 3, 7, AddressingMode::Absolute_X),
        OpCode::new(0x3b, "*RLA", 3, 7, AddressingMode::Absolute_Y),
        OpCode::new(0x23, "*RLA", 2, 8, AddressingMode::Indirect_X),
        OpCode::new(0x33, "*RLA", 2, 8, AddressingMode::Indirect_Y),

        //Shift right then XOR
        OpCode::new(0x47, "*SRE", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0x57, "*SRE", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0x4f, "*SRE", 3, 6, AddressingMode::Absolute),
        OpCode::new(0x5f, "*SRE", 3, 7, AddressingMode::Absolute_X),
        OpCode::new(0x5b, "*SRE", 3, 7, AddressingMode::Absolute_Y),
        OpCode::new(0x43, "*SRE", 2, 8, AddressingMode::Indirect_X),
        OpCode::new(0x53, "*SRE", 2, 8, AddressingMode::Indirect_Y),

        //Rotate right then add with carry
        OpCode::new(0x67, "*RRA", 2, 5, AddressingMode::ZeroPage),
        OpCode::new(0x77, "*RRA", 2, 6, AddressingMode::ZeroPage_X),
        OpCode::new(0x6f, "*RRA", 3, 6, AddressingMode::Absolute),
        OpCode::new(0x7f, "*RRA", 3, 7, AddressingMode::Absolute_X),
        OpCode::new(0x7b, "*RRA", 3, 7, AddressingMode::Absolute_Y),
        OpCode::new(0x63, "*RRA", 2, 8, AddressingMode::Indirect_X),
        OpCode::new(0x73, "*RRA", 2, 8, AddressingMode::Indirect_Y),
    ];

    pub static ref OPCODES_MAP: HashMap<u8, &'static OpCode> = {
        let mut map = HashMap::new();
        for cpuop in &*CPU_OP_CODES {
            map.insert(cpuop.code, cpuop);
        }
        map
    };
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_all_opcodes_present_and_unique() {
        let official = CPU_OP_CODES.iter().filter(|op| !op.mnemonic.starts_with('*')).count();
        assert_eq!(official, OFFICIAL_OPCODE_COUNT);
        assert_eq!(CPU_OP_CODES.len(), OFFICIAL_OPCODE_COUNT + UNOFFICIAL_OPCODE_COUNT);
        //if any code was listed twice, the map would have fewer entries than the vec
        assert_eq!(OPCODES_MAP.len(), CPU_OP_CODES.len());
    }
}
