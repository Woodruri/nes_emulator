/* 6502 has the following flags, each one bit:
Bit 0: Carry flag: set if last instruction caused overflow from bit 7 or underflow from bit 0
Bit 1:Zero flag: set if result of last op was 0
Bit 2:Interrupt disable: set if SEI (set interrupt disable instruction). While set, will ignore
    interrupts until CLI instruction is called
Bit 3:Decimal mode: set with SED (Set decimal flag) and disabled with CLD (Clear decimal flag) instructions
    while set, processor uses Binary Coded Decimal arithmatic during add or sub.
    The NES's CPU has BCD disabled in hardware, so the flag can be set but does nothing.
Bit 4:Break Command: Set when BRK instruction called and interrupt generated to process it.
    It doesn't really live in the register, it only appears in copies of status pushed to the stack.
Bit 5: Always set 1, unused
Bit 6:Overflow flag: set if during arithmetic op, invalid 2s complement is returned
Bit 7:Negative flag: set if result of last op had a 7th bit set to 1 */

use crate::opcodes;

const CARRY_FLAG:u8 = 0b0000_0001;
const ZERO_FLAG:u8 = 0b0000_0010;
const INTERRUPT_DISABLE:u8 = 0b0000_0100;
const DECIMAL_MODE:u8 = 0b0000_1000;
const BREAK_COMMAND:u8 = 0b0001_0000;
const UNUSED_FLAG:u8 = 0b0010_0000; //always reads as 1 on real hardware
const OVERFLOW_FLAG:u8 = 0b0100_0000;
const NEGATIVE_FLAG:u8 = 0b1000_0000;

const PROGRAM_COUNTER_READ_LOCATION:u16 = 0xFFFC;

//the stack lives in page 1 (0x0100 - 0x01FF) and grows downward
const STACK:u16 = 0x0100;
const STACK_RESET:u8 = 0xFD;
//APU and controller registers. not RAM, see mem_read/mem_write
const APU_IO_START:u16 = 0x4000;
const APU_IO_END:u16 = 0x4017;

//the reset sequence itself takes 7 cycles before the first instruction runs
const RESET_CYCLES:u64 = 7;

#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(non_camel_case_types)]
pub enum AddressingMode {
    Immediate,
    ZeroPage,
    ZeroPage_X,
    ZeroPage_Y,
    Absolute,
    Absolute_X,
    Absolute_Y,
    Indirect_X,
    Indirect_Y,
    NoneAddressing,
}

pub struct CPU {
    pub register_a: u8,
    pub register_x: u8,
    pub register_y: u8,
    pub status: u8,
    pub program_counter: u16,
    pub stack_pointer: u8,
    //total CPU cycles since power-on. the PPU runs 3 dots for each of these
    pub cycles: u64,
    memory: [u8; 0x10000],
}

//for little endian architecutre of NES :(
pub trait Mem {
    fn mem_read(&self, addr: u16) -> u8;

    fn mem_write(&mut self, addr: u16, data: u8);

    fn mem_read_u16(&self, pos: u16) -> u16 {
        let lo = self.mem_read(pos) as u16;
        let hi = self.mem_read(pos.wrapping_add(1)) as u16;
        (hi << 8) | lo
    }

    fn mem_write_u16(&mut self, pos: u16, data: u16) {
        let hi = (data >> 8) as u8;
        let lo = (data & 0xFF) as u8;
        self.mem_write(pos, lo);
        self.mem_write(pos.wrapping_add(1), hi);
    }
}

impl Mem for CPU {

    fn mem_read(&self, addr: u16) -> u8 {
        match addr {
            //stub: there is no APU or controller yet, so nothing drives these registers.
            //reads give $FF, which is also what the reference nestest.log shows for them
            APU_IO_START..=APU_IO_END => 0xFF,
            _ => self.memory[addr as usize],
        }
    }

    fn mem_write(&mut self, addr: u16, data: u8) {
        match addr {
            //stub: writes to the APU/controller registers are dropped, they aren't RAM
            APU_IO_START..=APU_IO_END => {}
            _ => self.memory[addr as usize] = data,
        }
    }
}

impl CPU {
    pub fn new() -> Self {
        CPU {
            register_a: 0,
            register_x: 0,
            register_y: 0,
            status: INTERRUPT_DISABLE | UNUSED_FLAG,
            program_counter: 0,
            stack_pointer: STACK_RESET,
            cycles: RESET_CYCLES,
            memory: [0 ; 0x10000],
        }
    }


    /*
    public funcs ================================================
    */

    pub fn reset(&mut self) {
        self.register_a = 0;
        self.register_x = 0;
        self.register_y = 0;
        self.stack_pointer = STACK_RESET;
        self.cycles = RESET_CYCLES;
        //power-up state: interrupts disabled, unused bit set
        self.status = INTERRUPT_DISABLE | UNUSED_FLAG;

        //NES is defined to read the PC from 0xFFFC on reset
        self.program_counter = self.mem_read_u16(PROGRAM_COUNTER_READ_LOCATION);
    }

    pub fn load(&mut self, program: Vec<u8>) {
        self.memory[0x8000 .. (0x8000 + program.len())].copy_from_slice(&program[..]);
        self.mem_write_u16(PROGRAM_COUNTER_READ_LOCATION, 0x8000);
    }

    pub fn load_and_read(&mut self, program: Vec<u8>) {
        self.load(program);
        self.reset();
        self.run();
    }

    pub fn run(&mut self) {
        self.run_with_callback(|_| {});
    }

    //main loop. callback runs before every instruction (used for tracing, input, rendering)
    pub fn run_with_callback<F>(&mut self, mut callback: F)
    where
        F: FnMut(&mut CPU),
    {
        loop {
            callback(self);
            if !self.step() {
                return;
            }
        }
    }

    //executes a single instruction and adds its cost to the cycle counter.
    //returns false if it was BRK, which stops the emulator for now
    pub fn step(&mut self) -> bool {
        let code = self.mem_read(self.program_counter);
        let opcode = opcodes::OPCODES_MAP.get(&code).unwrap_or_else(|| {
            panic!("unknown opcode {:#04x} at {:#06x}", code, self.program_counter)
        });
        self.program_counter = self.program_counter.wrapping_add(1);
        let mode = &opcode.mode;

        //base cost, plus one for read instructions whose indexed address crosses a page.
        //taken branches add their own extra cycles in branch()
        self.cycles += opcode.cycles as u64;
        if opcode.page_cross_penalty && self.page_crossed(mode) {
            self.cycles += 1;
        }

        //PC now points at the first operand byte (if any).
        //instructions that set the PC themselves return early to skip the
        //automatic advance at the bottom
        match code {

            //BRK: stops the emulator for now. Real interrupt handling comes with the PPU/NMI work
            0x00 => return false,

            //NOP
            0xea => {}

            //========================= ARITHMETIC ===================================
            0x69 | 0x65 | 0x75 | 0x6d | 0x7d | 0x79 | 0x61 | 0x71 => self.adc(mode),
            0xe9 | 0xe5 | 0xf5 | 0xed | 0xfd | 0xf9 | 0xe1 | 0xf1 => self.sbc(mode),

            0xc6 | 0xd6 | 0xce | 0xde => self.dec(mode),
            0xca => self.dex(),
            0x88 => self.dey(),

            0xe6 | 0xf6 | 0xee | 0xfe => self.inc(mode),
            0xe8 => self.inx(),
            0xc8 => self.iny(),

            //========================= LOGICAL ARITHMETIC ===================================
            0x29 | 0x25 | 0x35 | 0x2d | 0x3d | 0x39 | 0x21 | 0x31 => self.and(mode),
            0x49 | 0x45 | 0x55 | 0x4d | 0x5d | 0x59 | 0x41 | 0x51 => self.eor(mode),
            0x09 | 0x05 | 0x15 | 0x0d | 0x1d | 0x19 | 0x01 | 0x11 => self.ora(mode),

            //========================= BRANCH ===================================
            0x90 => if self.branch(!self.flag(CARRY_FLAG)) { return true },     //BCC
            0xb0 => if self.branch(self.flag(CARRY_FLAG)) { return true },      //BCS
            0xf0 => if self.branch(self.flag(ZERO_FLAG)) { return true },       //BEQ
            0xd0 => if self.branch(!self.flag(ZERO_FLAG)) { return true },      //BNE
            0x30 => if self.branch(self.flag(NEGATIVE_FLAG)) { return true },   //BMI
            0x10 => if self.branch(!self.flag(NEGATIVE_FLAG)) { return true },  //BPL
            0x70 => if self.branch(self.flag(OVERFLOW_FLAG)) { return true },   //BVS
            0x50 => if self.branch(!self.flag(OVERFLOW_FLAG)) { return true },  //BVC

            //JMP absolute
            0x4c => {
                self.program_counter = self.mem_read_u16(self.program_counter);
                return true;
            }
            //JMP indirect
            0x6c => {
                self.jmp_indirect();
                return true;
            }
            //JSR
            0x20 => {
                self.jsr();
                return true;
            }
            //RTS
            0x60 => {
                self.rts();
                return true;
            }
            //RTI
            0x40 => {
                self.rti();
                return true;
            }

            //========================= SHIFTS ===================================
            0x0a => self.asl_accumulator(),
            0x06 | 0x16 | 0x0e | 0x1e => self.asl(mode),
            0x4a => self.lsr_accumulator(),
            0x46 | 0x56 | 0x4e | 0x5e => self.lsr(mode),
            0x2a => self.rol_accumulator(),
            0x26 | 0x36 | 0x2e | 0x3e => self.rol(mode),
            0x6a => self.ror_accumulator(),
            0x66 | 0x76 | 0x6e | 0x7e => self.ror(mode),

            //========================= COMPARES ===================================
            0xc9 | 0xc5 | 0xd5 | 0xcd | 0xdd | 0xd9 | 0xc1 | 0xd1 => self.compare(mode, self.register_a),
            0xe0 | 0xe4 | 0xec => self.compare(mode, self.register_x),
            0xc0 | 0xc4 | 0xcc => self.compare(mode, self.register_y),

            //========================= STORES & LOADS ===================================
            0xa9 | 0xa5 | 0xb5 | 0xad | 0xbd | 0xb9 | 0xa1 | 0xb1 => self.lda(mode),
            0xa2 | 0xa6 | 0xb6 | 0xae | 0xbe => self.ldx(mode),
            0xa0 | 0xa4 | 0xb4 | 0xac | 0xbc => self.ldy(mode),

            0x85 | 0x95 | 0x8d | 0x9d | 0x99 | 0x81 | 0x91 => self.sta(mode),
            0x86 | 0x96 | 0x8e => self.stx(mode),
            0x84 | 0x94 | 0x8c => self.sty(mode),

            //========================= FLAGS ===================================
            0x24 | 0x2c => self.bit(mode),

            0x18 => self.set_flag(CARRY_FLAG, false),        //CLC
            0xd8 => self.set_flag(DECIMAL_MODE, false),      //CLD
            0x58 => self.set_flag(INTERRUPT_DISABLE, false), //CLI
            0xb8 => self.set_flag(OVERFLOW_FLAG, false),     //CLV
            0x38 => self.set_flag(CARRY_FLAG, true),         //SEC
            0xf8 => self.set_flag(DECIMAL_MODE, true),       //SED
            0x78 => self.set_flag(INTERRUPT_DISABLE, true),  //SEI

            //========================= STACK ===================================
            0x48 => self.stack_push(self.register_a), //PHA
            0x08 => self.php(),
            0x68 => self.pla(),
            0x28 => self.plp(),

            //========================= TRANSFERS ===================================
            0xaa => self.tax(),
            0xa8 => self.tay(),
            0xba => self.tsx(),
            0x8a => self.txa(),
            0x9a => self.stack_pointer = self.register_x, //TXS, the only transfer that doesn't touch flags
            0x98 => self.tya(),

            //========================= UNOFFICIAL ===================================
            //not documented by MOS, but they behave consistently on real hardware and nestest checks them

            //NOPs: implied, immediate, zero page (,X) and absolute (,X). the operand is skipped
            0x1a | 0x3a | 0x5a | 0x7a | 0xda | 0xfa => {}
            0x80 | 0x82 | 0x89 | 0xc2 | 0xe2 => {}
            0x04 | 0x44 | 0x64 | 0x14 | 0x34 | 0x54 | 0x74 | 0xd4 | 0xf4 => {}
            0x0c | 0x1c | 0x3c | 0x5c | 0x7c | 0xdc | 0xfc => {}

            0xa7 | 0xb7 | 0xaf | 0xbf | 0xa3 | 0xb3 => self.lax(mode),
            0x87 | 0x97 | 0x8f | 0x83 => self.sax(mode),
            0xeb => self.sbc(mode), //same as 0xe9

            0xc7 | 0xd7 | 0xcf | 0xdf | 0xdb | 0xc3 | 0xd3 => self.dcp(mode),
            0xe7 | 0xf7 | 0xef | 0xff | 0xfb | 0xe3 | 0xf3 => self.isb(mode),
            0x07 | 0x17 | 0x0f | 0x1f | 0x1b | 0x03 | 0x13 => self.slo(mode),
            0x27 | 0x37 | 0x2f | 0x3f | 0x3b | 0x23 | 0x33 => self.rla(mode),
            0x47 | 0x57 | 0x4f | 0x5f | 0x5b | 0x43 | 0x53 => self.sre(mode),
            0x67 | 0x77 | 0x6f | 0x7f | 0x7b | 0x63 | 0x73 => self.rra(mode),

            //in the table but not handled above
            _ => todo!("opcode {:#04x} ({}) is not implemented", code, opcode.mnemonic),
        }

        //skip past the operand bytes
        self.program_counter = self.program_counter.wrapping_add((opcode.len - 1) as u16);

        true
    }


    /*
    op codes ================================================
    */

    //---------------- loads & stores ----------------

    fn lda(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let value = self.mem_read(addr);

        self.register_a = value;
        self.update_zero_and_negative_flags(self.register_a);
    }

    fn ldx(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.register_x = self.mem_read(addr);
        self.update_zero_and_negative_flags(self.register_x);
    }

    fn ldy(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.register_y = self.mem_read(addr);
        self.update_zero_and_negative_flags(self.register_y);
    }

    fn sta(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.mem_write(addr, self.register_a);
    }

    fn stx(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.mem_write(addr, self.register_x);
    }

    fn sty(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.mem_write(addr, self.register_y);
    }

    //---------------- transfers ----------------

    fn tax(&mut self) {
        self.register_x = self.register_a;
        self.update_zero_and_negative_flags(self.register_x);
    }

    fn tay(&mut self) {
        self.register_y = self.register_a;
        self.update_zero_and_negative_flags(self.register_y);
    }

    fn tsx(&mut self) {
        self.register_x = self.stack_pointer;
        self.update_zero_and_negative_flags(self.register_x);
    }

    fn txa(&mut self) {
        self.register_a = self.register_x;
        self.update_zero_and_negative_flags(self.register_a);
    }

    fn tya(&mut self) {
        self.register_a = self.register_y;
        self.update_zero_and_negative_flags(self.register_a);
    }

    //---------------- arithmetic ----------------

    fn adc(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);
        self.add_to_register_a(data);
    }

    //A - M - (1 - C) is the same as A + !M + C, which is how the hardware does it
    fn sbc(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);
        self.add_to_register_a(!data);
    }

    fn add_to_register_a(&mut self, data: u8) {
        let carry_in = self.flag(CARRY_FLAG) as u16;
        let sum = self.register_a as u16 + data as u16 + carry_in;
        let result = sum as u8;

        self.set_flag(CARRY_FLAG, sum > 0xFF);

        //overflow: both inputs had the same sign, but the result's sign is different
        let overflow = (self.register_a ^ result) & (data ^ result) & 0x80 != 0;
        self.set_flag(OVERFLOW_FLAG, overflow);

        self.register_a = result;
        self.update_zero_and_negative_flags(self.register_a);
    }

    fn inc(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr).wrapping_add(1);
        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);
    }

    fn dec(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr).wrapping_sub(1);
        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);
    }

    fn inx(&mut self) {
        self.register_x = self.register_x.wrapping_add(1);
        self.update_zero_and_negative_flags(self.register_x);
    }

    fn iny(&mut self) {
        self.register_y = self.register_y.wrapping_add(1);
        self.update_zero_and_negative_flags(self.register_y);
    }

    fn dex(&mut self) {
        self.register_x = self.register_x.wrapping_sub(1);
        self.update_zero_and_negative_flags(self.register_x);
    }

    fn dey(&mut self) {
        self.register_y = self.register_y.wrapping_sub(1);
        self.update_zero_and_negative_flags(self.register_y);
    }

    //---------------- logic ----------------

    fn and(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.register_a &= self.mem_read(addr);
        self.update_zero_and_negative_flags(self.register_a);
    }

    fn eor(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.register_a ^= self.mem_read(addr);
        self.update_zero_and_negative_flags(self.register_a);
    }

    fn ora(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.register_a |= self.mem_read(addr);
        self.update_zero_and_negative_flags(self.register_a);
    }

    //Z from A & M, but N and V are copied straight from bits 7 and 6 of M
    fn bit(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);
        self.set_flag(ZERO_FLAG, self.register_a & data == 0);
        self.set_flag(NEGATIVE_FLAG, data & 0b1000_0000 != 0);
        self.set_flag(OVERFLOW_FLAG, data & 0b0100_0000 != 0);
    }

    //CMP/CPX/CPY: carry = register >= value, Z and N come from register - value
    fn compare(&mut self, mode: &AddressingMode, register: u8) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);
        self.set_flag(CARRY_FLAG, register >= data);
        self.update_zero_and_negative_flags(register.wrapping_sub(data));
    }

    //---------------- shifts ----------------
    //each shift has an accumulator version and a memory version.
    //the carry flag receives the bit that falls off the end

    fn asl_value(&mut self, data: u8) -> u8 {
        self.set_flag(CARRY_FLAG, data & 0b1000_0000 != 0);
        let result = data << 1;
        self.update_zero_and_negative_flags(result);
        result
    }

    fn lsr_value(&mut self, data: u8) -> u8 {
        self.set_flag(CARRY_FLAG, data & 1 != 0);
        let result = data >> 1;
        self.update_zero_and_negative_flags(result);
        result
    }

    //rotates are shifts where the old carry fills the empty bit
    fn rol_value(&mut self, data: u8) -> u8 {
        let carry_in = self.flag(CARRY_FLAG) as u8;
        self.set_flag(CARRY_FLAG, data & 0b1000_0000 != 0);
        let result = (data << 1) | carry_in;
        self.update_zero_and_negative_flags(result);
        result
    }

    fn ror_value(&mut self, data: u8) -> u8 {
        let carry_in = self.flag(CARRY_FLAG) as u8;
        self.set_flag(CARRY_FLAG, data & 1 != 0);
        let result = (data >> 1) | (carry_in << 7);
        self.update_zero_and_negative_flags(result);
        result
    }

    fn asl_accumulator(&mut self) {
        self.register_a = self.asl_value(self.register_a);
    }

    fn lsr_accumulator(&mut self) {
        self.register_a = self.lsr_value(self.register_a);
    }

    fn rol_accumulator(&mut self) {
        self.register_a = self.rol_value(self.register_a);
    }

    fn ror_accumulator(&mut self) {
        self.register_a = self.ror_value(self.register_a);
    }

    fn asl(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let result = self.asl_value(self.mem_read(addr));
        self.mem_write(addr, result);
    }

    fn lsr(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let result = self.lsr_value(self.mem_read(addr));
        self.mem_write(addr, result);
    }

    fn rol(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let result = self.rol_value(self.mem_read(addr));
        self.mem_write(addr, result);
    }

    fn ror(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let result = self.ror_value(self.mem_read(addr));
        self.mem_write(addr, result);
    }

    //---------------- jumps & branches ----------------

    //operand is a signed offset from the address of the next instruction.
    //returns true if the branch was taken (PC already updated)
    fn branch(&mut self, condition: bool) -> bool {
        if !condition {
            return false;
        }
        let offset = self.mem_read(self.program_counter) as i8;
        let next_instruction = self.program_counter.wrapping_add(1);
        let target = next_instruction.wrapping_add(offset as u16);

        //a taken branch costs 1 extra cycle, 2 if the target is on a different page
        self.cycles += 1;
        if next_instruction & 0xFF00 != target & 0xFF00 {
            self.cycles += 1;
        }

        self.program_counter = target;
        true
    }

    //hardware bug: if the pointer is at $xxFF, the high byte is read from $xx00
    //instead of crossing into the next page
    fn jmp_indirect(&mut self) {
        let ptr = self.mem_read_u16(self.program_counter);
        let target = if ptr & 0x00FF == 0x00FF {
            let lo = self.mem_read(ptr) as u16;
            let hi = self.mem_read(ptr & 0xFF00) as u16;
            (hi << 8) | lo
        } else {
            self.mem_read_u16(ptr)
        };
        self.program_counter = target;
    }

    //pushes the address of the last byte of the JSR instruction, RTS adds the 1 back
    fn jsr(&mut self) {
        let return_addr = self.program_counter.wrapping_add(1);
        self.stack_push_u16(return_addr);
        self.program_counter = self.mem_read_u16(self.program_counter);
    }

    fn rts(&mut self) {
        self.program_counter = self.stack_pop_u16().wrapping_add(1);
    }

    fn rti(&mut self) {
        self.plp();
        self.program_counter = self.stack_pop_u16();
    }

    //---------------- unofficial ops ----------------
    //most of these are two official instructions fused together:
    //a read-modify-write on memory followed by an operation on A with the result

    //LDA + LDX in one
    fn lax(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let value = self.mem_read(addr);
        self.register_a = value;
        self.register_x = value;
        self.update_zero_and_negative_flags(value);
    }

    //stores A & X, no flags touched
    fn sax(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.mem_write(addr, self.register_a & self.register_x);
    }

    //DEC then CMP
    fn dcp(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr).wrapping_sub(1);
        self.mem_write(addr, data);
        self.set_flag(CARRY_FLAG, self.register_a >= data);
        self.update_zero_and_negative_flags(self.register_a.wrapping_sub(data));
    }

    //INC then SBC (also known as ISC)
    fn isb(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr).wrapping_add(1);
        self.mem_write(addr, data);
        self.add_to_register_a(!data);
    }

    //ASL then ORA
    fn slo(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let result = self.asl_value(self.mem_read(addr));
        self.mem_write(addr, result);
        self.register_a |= result;
        self.update_zero_and_negative_flags(self.register_a);
    }

    //ROL then AND
    fn rla(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let result = self.rol_value(self.mem_read(addr));
        self.mem_write(addr, result);
        self.register_a &= result;
        self.update_zero_and_negative_flags(self.register_a);
    }

    //LSR then EOR
    fn sre(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let result = self.lsr_value(self.mem_read(addr));
        self.mem_write(addr, result);
        self.register_a ^= result;
        self.update_zero_and_negative_flags(self.register_a);
    }

    //ROR then ADC. the carry that ROR shifts out feeds straight into the add
    fn rra(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let result = self.ror_value(self.mem_read(addr));
        self.mem_write(addr, result);
        self.add_to_register_a(result);
    }

    //---------------- stack ops ----------------

    fn pla(&mut self) {
        self.register_a = self.stack_pop();
        self.update_zero_and_negative_flags(self.register_a);
    }

    //the pushed copy always has the break and unused bits set
    fn php(&mut self) {
        self.stack_push(self.status | BREAK_COMMAND | UNUSED_FLAG);
    }

    //break bit is ignored when pulled, unused bit always reads 1
    fn plp(&mut self) {
        self.status = (self.stack_pop() & !BREAK_COMMAND) | UNUSED_FLAG;
    }


    /*
    support funcs ================================================
    */

    fn get_operand_address(&self, mode: &AddressingMode) -> u16 {
        self.get_absolute_address(mode, self.program_counter)
    }

    //resolves the address an instruction operates on, given where its operand bytes start.
    //public so the tracer can resolve addresses before the instruction runs
    pub fn get_absolute_address(&self, mode: &AddressingMode, addr: u16) -> u16 {

        match mode {

            AddressingMode::Immediate => addr,

            //only zero page (first 256 locations)
            AddressingMode::ZeroPage => self.mem_read(addr) as u16,

            //full memory space (2 byte address)
            AddressingMode::Absolute => self.mem_read_u16(addr),

            //zero page + register, wraps around inside the zero page
            AddressingMode::ZeroPage_X => {
                let pos = self.mem_read(addr);
                pos.wrapping_add(self.register_x) as u16
            }
            AddressingMode::ZeroPage_Y => {
                let pos = self.mem_read(addr);
                pos.wrapping_add(self.register_y) as u16
            }
            //same as zeropage, except full range
            AddressingMode::Absolute_X => {
                let base = self.mem_read_u16(addr);
                base.wrapping_add(self.register_x as u16)
            }
            AddressingMode::Absolute_Y => {
                let base = self.mem_read_u16(addr);
                base.wrapping_add(self.register_y as u16)
            }

            //adds X to the zero page operand, then reads the 2 byte address stored there
            AddressingMode::Indirect_X => {
                let base = self.mem_read(addr);

                let ptr: u8 = base.wrapping_add(self.register_x);
                let lo = self.mem_read(ptr as u16);
                let hi = self.mem_read(ptr.wrapping_add(1) as u16);
                (hi as u16) << 8 | (lo as u16)
            }
            //dereferences zero page pointer, then adds Y to the resulting address
            AddressingMode::Indirect_Y => {
                let ptr = self.mem_read(addr);

                let lo = self.mem_read(ptr as u16);
                let hi = self.mem_read(ptr.wrapping_add(1) as u16);
                let deref_base = (hi as u16) << 8 | (lo as u16);
                deref_base.wrapping_add(self.register_y as u16)
            }
            AddressingMode::NoneAddressing => {
                panic!("mode {:?} is not supported", mode);
            }
        }
    }

    //true if indexing moves the address onto a different page than the base address.
    //only the indexed modes can do that. PC must point at the operand bytes
    fn page_crossed(&self, mode: &AddressingMode) -> bool {
        let operand = self.program_counter;
        let (base, index) = match mode {
            AddressingMode::Absolute_X => (self.mem_read_u16(operand), self.register_x),
            AddressingMode::Absolute_Y => (self.mem_read_u16(operand), self.register_y),
            AddressingMode::Indirect_Y => {
                let ptr = self.mem_read(operand);
                let lo = self.mem_read(ptr as u16) as u16;
                let hi = self.mem_read(ptr.wrapping_add(1) as u16) as u16;
                ((hi << 8) | lo, self.register_y)
            }
            _ => return false,
        };
        base & 0xFF00 != base.wrapping_add(index as u16) & 0xFF00
    }

    fn flag(&self, flag: u8) -> bool {
        self.status & flag != 0
    }

    fn set_flag(&mut self, flag: u8, value: bool) {
        if value {
            self.status |= flag;
        } else {
            self.status &= !flag;
        }
    }

    fn update_zero_and_negative_flags(&mut self, register: u8) {
        //set 0 flag if param == 0, unset it if not
        self.set_flag(ZERO_FLAG, register == 0);
        //set negative flag if 7th bit is set, unset it if not
        self.set_flag(NEGATIVE_FLAG, register & NEGATIVE_FLAG != 0);
    }

    //push writes then decrements, pop increments then reads
    fn stack_push(&mut self, data: u8) {
        self.mem_write(STACK + self.stack_pointer as u16, data);
        self.stack_pointer = self.stack_pointer.wrapping_sub(1);
    }

    fn stack_pop(&mut self) -> u8 {
        self.stack_pointer = self.stack_pointer.wrapping_add(1);
        self.mem_read(STACK + self.stack_pointer as u16)
    }

    //high byte first, so the low byte ends up at the lower address
    fn stack_push_u16(&mut self, data: u16) {
        self.stack_push((data >> 8) as u8);
        self.stack_push((data & 0xFF) as u8);
    }

    fn stack_pop_u16(&mut self) -> u16 {
        let lo = self.stack_pop() as u16;
        let hi = self.stack_pop() as u16;
        (hi << 8) | lo
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_0xa9_lda_immediate_load_data(){
        let mut cpu = CPU::new();
        let instruction_set = vec![0xa9, 0x05, 0x00];

        cpu.load_and_read(instruction_set);

        assert_eq!(cpu.register_a, 0x05);
        assert!(cpu.status & ZERO_FLAG == 0b00);
        assert!(cpu.status & NEGATIVE_FLAG == 0);
    }

    #[test]
    fn test_0xa9_lda_zero_flag() {
        let mut cpu = CPU::new();
        let instruction_set = vec![0xa9, 0x00, 0x00];

        cpu.load_and_read(instruction_set);
        assert!(cpu.status & ZERO_FLAG == 0b10);
    }

    #[test]
    fn test_0xaa_tax_move_a_to_x() {
        let mut cpu=CPU::new();
        let instruction_set = vec![0xa9, 0x0a, 0xaa, 0x00];
        cpu.load_and_read(instruction_set);

        assert_eq!(cpu.register_x, 10);
    }

    #[test]
    fn test_0xe8_inx_overflow() {
        let mut cpu = CPU::new();
        let instruction_set = vec![0xa9, 0xff, 0xaa, 0xe8, 0xe8, 0x00];
        cpu.load_and_read(instruction_set);

        assert_eq!(cpu.register_x, 1);
    }

    #[test]
    fn test_all_5_ops_together() {
        let mut cpu = CPU::new();
        let instruction_set = vec![0xa9, 0xc0, 0xaa, 0xe8, 0x00];
        cpu.load_and_read(instruction_set);

        assert_eq!(cpu.register_x, 0xc1)
    }

    //runs every opcode in the table once with zeroed operands.
    //catches any opcode that is in the table but missing from the match in run()
    #[test]
    fn test_every_opcode_is_handled() {
        for op in opcodes::CPU_OP_CODES.iter() {
            let mut cpu = CPU::new();
            cpu.load_and_read(vec![op.code, 0x00, 0x00, 0x00]);
        }
    }

    #[test]
    fn test_lda_from_memory_zero_page() {
        let mut cpu = CPU::new();
        cpu.mem_write(0x10, 0x55);
        cpu.load_and_read(vec![0xa5, 0x10, 0x00]);
        assert_eq!(cpu.register_a, 0x55);
    }

    #[test]
    fn test_ldx_ldy_stx_sty() {
        let mut cpu = CPU::new();
        //LDX #$12, LDY #$34, STX $20, STY $21
        cpu.load_and_read(vec![0xa2, 0x12, 0xa0, 0x34, 0x86, 0x20, 0x84, 0x21, 0x00]);
        assert_eq!(cpu.mem_read(0x20), 0x12);
        assert_eq!(cpu.mem_read(0x21), 0x34);
    }

    #[test]
    fn test_sta_absolute_x() {
        let mut cpu = CPU::new();
        //LDX #$05, LDA #$AB, STA $0300,X
        cpu.load_and_read(vec![0xa2, 0x05, 0xa9, 0xab, 0x9d, 0x00, 0x03, 0x00]);
        assert_eq!(cpu.mem_read(0x0305), 0xab);
    }

    #[test]
    fn test_indirect_y() {
        let mut cpu = CPU::new();
        //pointer at $10 -> $0400, plus Y = 3 -> $0403
        cpu.mem_write_u16(0x10, 0x0400);
        cpu.mem_write(0x0403, 0x77);
        //LDY #$03, LDA ($10),Y
        cpu.load_and_read(vec![0xa0, 0x03, 0xb1, 0x10, 0x00]);
        assert_eq!(cpu.register_a, 0x77);
    }

    #[test]
    fn test_adc_carry_and_overflow() {
        let mut cpu = CPU::new();
        //0x50 + 0x50 = 0xA0: positive + positive = negative -> overflow, no carry
        cpu.load_and_read(vec![0xa9, 0x50, 0x69, 0x50, 0x00]);
        assert_eq!(cpu.register_a, 0xa0);
        assert!(cpu.status & OVERFLOW_FLAG != 0);
        assert!(cpu.status & CARRY_FLAG == 0);

        //0xFF + 0x02 = 0x101 -> carry, result 0x01, no overflow
        let mut cpu = CPU::new();
        cpu.load_and_read(vec![0xa9, 0xff, 0x69, 0x02, 0x00]);
        assert_eq!(cpu.register_a, 0x01);
        assert!(cpu.status & CARRY_FLAG != 0);
        assert!(cpu.status & OVERFLOW_FLAG == 0);
    }

    #[test]
    fn test_sbc() {
        let mut cpu = CPU::new();
        //SEC, LDA #$10, SBC #$03 -> 0x0D, carry stays set (no borrow)
        cpu.load_and_read(vec![0x38, 0xa9, 0x10, 0xe9, 0x03, 0x00]);
        assert_eq!(cpu.register_a, 0x0d);
        assert!(cpu.status & CARRY_FLAG != 0);

        //SEC, LDA #$03, SBC #$10 -> 0xF3, carry clear (borrow)
        let mut cpu = CPU::new();
        cpu.load_and_read(vec![0x38, 0xa9, 0x03, 0xe9, 0x10, 0x00]);
        assert_eq!(cpu.register_a, 0xf3);
        assert!(cpu.status & CARRY_FLAG == 0);
    }

    #[test]
    fn test_compare_sets_carry_and_zero() {
        let mut cpu = CPU::new();
        //LDA #$20, CMP #$20
        cpu.load_and_read(vec![0xa9, 0x20, 0xc9, 0x20, 0x00]);
        assert!(cpu.status & ZERO_FLAG != 0);
        assert!(cpu.status & CARRY_FLAG != 0);
    }

    #[test]
    fn test_branch_loop() {
        let mut cpu = CPU::new();
        //LDX #$05, loop: INY, DEX, BNE loop (-4)
        cpu.load_and_read(vec![0xa2, 0x05, 0xc8, 0xca, 0xd0, 0xfc, 0x00]);
        assert_eq!(cpu.register_x, 0);
        assert_eq!(cpu.register_y, 5);
    }

    #[test]
    fn test_jmp_absolute() {
        let mut cpu = CPU::new();
        //JMP $8005, LDA #$01 (skipped), LDA #$02 at $8005
        cpu.load_and_read(vec![0x4c, 0x05, 0x80, 0xa9, 0x01, 0xa9, 0x02, 0x00]);
        assert_eq!(cpu.register_a, 0x02);
    }

    #[test]
    fn test_jmp_indirect_page_bug() {
        let mut cpu = CPU::new();
        //pointer at $02FF. low byte from $02FF, high byte from $0200 (not $0300)
        cpu.mem_write(0x02ff, 0x00);
        cpu.mem_write(0x0200, 0x90);
        cpu.mem_write(0x0300, 0x12); //would be used if the bug weren't emulated
        cpu.mem_write(0x9000, 0xa9); //LDA #$42 at $9000
        cpu.mem_write(0x9001, 0x42);
        cpu.load_and_read(vec![0x6c, 0xff, 0x02]);
        assert_eq!(cpu.register_a, 0x42);
    }

    #[test]
    fn test_jsr_rts() {
        let mut cpu = CPU::new();
        //$8000 JSR $8006, $8003 LDX #$09, $8005 BRK, $8006 LDA #$07, $8008 RTS
        cpu.load_and_read(vec![0x20, 0x06, 0x80, 0xa2, 0x09, 0x00, 0xa9, 0x07, 0x60]);
        assert_eq!(cpu.register_a, 0x07);
        assert_eq!(cpu.register_x, 0x09);
        assert_eq!(cpu.stack_pointer, STACK_RESET); //stack balanced again
    }

    #[test]
    fn test_pha_pla() {
        let mut cpu = CPU::new();
        //LDA #$33, PHA, LDA #$00, PLA
        cpu.load_and_read(vec![0xa9, 0x33, 0x48, 0xa9, 0x00, 0x68, 0x00]);
        assert_eq!(cpu.register_a, 0x33);
        assert_eq!(cpu.stack_pointer, STACK_RESET);
    }

    #[test]
    fn test_php_sets_break_bit_on_stack_only() {
        let mut cpu = CPU::new();
        //SEC, PHP
        cpu.load_and_read(vec![0x38, 0x08, 0x00]);
        let pushed = cpu.mem_read(STACK + STACK_RESET as u16);
        assert!(pushed & BREAK_COMMAND != 0);
        assert!(pushed & CARRY_FLAG != 0);
        assert!(cpu.status & BREAK_COMMAND == 0);
    }

    #[test]
    fn test_shifts_and_rotates() {
        let mut cpu = CPU::new();
        //LDA #$81, ASL A -> 0x02, carry set
        cpu.load_and_read(vec![0xa9, 0x81, 0x0a, 0x00]);
        assert_eq!(cpu.register_a, 0x02);
        assert!(cpu.status & CARRY_FLAG != 0);

        let mut cpu = CPU::new();
        //SEC, LDA #$01, ROR A -> 0x80 (old carry into bit 7), carry set (bit 0 fell out)
        cpu.load_and_read(vec![0x38, 0xa9, 0x01, 0x6a, 0x00]);
        assert_eq!(cpu.register_a, 0x80);
        assert!(cpu.status & CARRY_FLAG != 0);

        let mut cpu = CPU::new();
        //memory version: LSR $10 with $10 = 0x03 -> 0x01, carry set
        cpu.mem_write(0x10, 0x03);
        cpu.load_and_read(vec![0x46, 0x10, 0x00]);
        assert_eq!(cpu.mem_read(0x10), 0x01);
        assert!(cpu.status & CARRY_FLAG != 0);
    }

    #[test]
    fn test_bit() {
        let mut cpu = CPU::new();
        //$10 = 0xC0, LDA #$01, BIT $10 -> Z set (0x01 & 0xC0 == 0), N and V copied from memory
        cpu.mem_write(0x10, 0xc0);
        cpu.load_and_read(vec![0xa9, 0x01, 0x24, 0x10, 0x00]);
        assert!(cpu.status & ZERO_FLAG != 0);
        assert!(cpu.status & NEGATIVE_FLAG != 0);
        assert!(cpu.status & OVERFLOW_FLAG != 0);
    }

    #[test]
    fn test_callback_runs_before_each_instruction() {
        let mut cpu = CPU::new();
        cpu.load(vec![0xa9, 0x01, 0xaa, 0xe8, 0x00]);
        cpu.reset();
        let mut seen_pcs = Vec::new();
        cpu.run_with_callback(|cpu| seen_pcs.push(cpu.program_counter));
        assert_eq!(seen_pcs, vec![0x8000, 0x8002, 0x8003, 0x8004]);
    }
}
