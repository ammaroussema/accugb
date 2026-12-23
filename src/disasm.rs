// disassembler for the gb cpu instruction set, used for debugging and logging!
const REG_NAMES: [&str; 8] = ["B", "C", "D", "E", "H", "L", "(HL)", "A"];
const RP_NAMES: [&str; 4] = ["BC", "DE", "HL", "SP"];
const RP2_NAMES: [&str; 4] = ["BC", "DE", "HL", "AF"];
const COND_NAMES: [&str; 4] = ["NZ", "Z", "NC", "C"];
const ALU_NAMES: [&str; 8] = ["ADD", "ADC", "SUB", "SBC", "AND", "XOR", "OR", "CP"];
const CB_NAMES: [&str; 8] = ["RLC", "RRC", "RL", "RR", "SLA", "SRA", "SWAP", "SRL"];

fn hex8(v: u8) -> String {
    format!("${:02X}", v)
}

fn hex16(v: u16) -> String {
    format!("${:04X}", v)
}

fn signed8(v: u8) -> String {
    let s = v as i8;
    if s >= 0 {
        format!("+{}", s)
    } else {
        format!("{}", s)
    }
}

// disassemble a single instruction!
pub fn disassemble_one<F: Fn(u16) -> u8>(addr: u16, read: &F) -> (String, u8) {
    let op = read(addr);
    let b1 = read(addr.wrapping_add(1));
    let b2 = read(addr.wrapping_add(2));
    let nn = (b2 as u16) << 8 | b1 as u16;
    match op {
        0x00 => ("NOP".to_owned(), 1),
        0x10 => ("STOP".to_owned(), 2),
        0x76 => ("HALT".to_owned(), 1),
        0x07 => ("RLCA".to_owned(), 1),
        0x0F => ("RRCA".to_owned(), 1),
        0x17 => ("RLA".to_owned(), 1),
        0x1F => ("RRA".to_owned(), 1),
        0x27 => ("DAA".to_owned(), 1),
        0x2F => ("CPL".to_owned(), 1),
        0x37 => ("SCF".to_owned(), 1),
        0x3F => ("CCF".to_owned(), 1),
        0xC9 => ("RET".to_owned(), 1),
        0xD9 => ("RETI".to_owned(), 1),
        0xE9 => ("JP HL".to_owned(), 1),
        0xF3 => ("DI".to_owned(), 1),
        0xFB => ("EI".to_owned(), 1),
        0xE2 => ("LD (C),A".to_owned(), 1),
        0xF2 => ("LD A,(C)".to_owned(), 1),
        0x08 => (format!("LD ({}),SP", hex16(nn)), 3),
        0x02 => ("LD (BC),A".to_owned(), 1),
        0x12 => ("LD (DE),A".to_owned(), 1),
        0x22 => ("LD (HL+),A".to_owned(), 1),
        0x32 => ("LD (HL-),A".to_owned(), 1),
        0x0A => ("LD A,(BC)".to_owned(), 1),
        0x1A => ("LD A,(DE)".to_owned(), 1),
        0x2A => ("LD A,(HL+)".to_owned(), 1),
        0x3A => ("LD A,(HL-)".to_owned(), 1),
        0x18 => {
            let target = addr.wrapping_add(2).wrapping_add(b1 as i8 as u16);
            (format!("JR {}", hex16(target)), 2)
        }
        0x20 | 0x28 | 0x30 | 0x38 => {
            let cc = COND_NAMES[((op >> 3) & 3) as usize];
            let target = addr.wrapping_add(2).wrapping_add(b1 as i8 as u16);
            (format!("JR {},{}", cc, hex16(target)), 2)
        }
        0xC3 => (format!("JP {}", hex16(nn)), 3),
        0xC2 | 0xCA | 0xD2 | 0xDA => {
            let cc = COND_NAMES[((op >> 3) & 3) as usize];
            (format!("JP {},{}", cc, hex16(nn)), 3)
        }
        0xCD => (format!("CALL {}", hex16(nn)), 3),
        0xC4 | 0xCC | 0xD4 | 0xDC => {
            let cc = COND_NAMES[((op >> 3) & 3) as usize];
            (format!("CALL {},{}", cc, hex16(nn)), 3)
        }
        0xC0 | 0xC8 | 0xD0 | 0xD8 => {
            let cc = COND_NAMES[((op >> 3) & 3) as usize];
            (format!("RET {}", cc), 1)
        }
        0xC1 | 0xC5 | 0xD1 | 0xD5 | 0xE1 | 0xE5 | 0xF1 | 0xF5 => {
            let rp = RP2_NAMES[((op >> 4) & 3) as usize];
            if op & 0x04 == 0 {
                (format!("POP {}", rp), 1)
            } else {
                (format!("PUSH {}", rp), 1)
            }
        }
        0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => {
            (format!("RST {}", hex8(op & 0x38)), 1)
        }
        0xE0 => (format!("LDH (${:04X}),A", 0xFF00u16 | b1 as u16), 2),
        0xF0 => (format!("LDH A,(${:04X})", 0xFF00u16 | b1 as u16), 2),
        0xE8 => (format!("ADD SP,{}", signed8(b1)), 2),
        0xF8 => (format!("LD HL,SP{}", signed8(b1)), 2),
        0xEA => (format!("LD ({}),A", hex16(nn)), 3),
        0xFA => (format!("LD A,({})", hex16(nn)), 3),
        0xCB => {
            let cb_reg = REG_NAMES[(b1 & 7) as usize];
            let text = match b1 {
                0x00..=0x3F => {
                    format!("{} {}", CB_NAMES[((b1 >> 3) & 7) as usize], cb_reg)
                }
                0x40..=0x7F => format!("BIT {},{}", (b1 >> 3) & 7, cb_reg),
                0x80..=0xBF => format!("RES {},{}", (b1 >> 3) & 7, cb_reg),
                _ => format!("SET {},{}", (b1 >> 3) & 7, cb_reg),
            };
            (text, 2)
        }
        0x40..=0x7F => {
            let dst = REG_NAMES[((op >> 3) & 7) as usize];
            let src = REG_NAMES[(op & 7) as usize];
            (format!("LD {},{}", dst, src), 1)
        }
        0x80..=0xBF => {
            let alu = ALU_NAMES[((op >> 3) & 7) as usize];
            let src = REG_NAMES[(op & 7) as usize];
            if alu == "CP" {
                (format!("CP {}", src), 1)
            } else {
                (format!("{} A,{}", alu, src), 1)
            }
        }
        _ if op & 0xC7 == 0x06 => {
            let reg = REG_NAMES[((op >> 3) & 7) as usize];
            (format!("LD {},{}", reg, hex8(b1)), 2)
        }
        _ if op & 0xC7 == 0x04 => {
            let reg = REG_NAMES[((op >> 3) & 7) as usize];
            (format!("INC {}", reg), 1)
        }
        _ if op & 0xC7 == 0x05 => {
            let reg = REG_NAMES[((op >> 3) & 7) as usize];
            (format!("DEC {}", reg), 1)
        }
        _ if op & 0xCF == 0x01 => {
            let rp = RP_NAMES[((op >> 4) & 3) as usize];
            (format!("LD {},{}", rp, hex16(nn)), 3)
        }
        _ if op & 0xCF == 0x03 => {
            let rp = RP_NAMES[((op >> 4) & 3) as usize];
            (format!("INC {}", rp), 1)
        }
        _ if op & 0xCF == 0x09 => {
            let rp = RP_NAMES[((op >> 4) & 3) as usize];
            (format!("ADD HL,{}", rp), 1)
        }
        _ if op & 0xCF == 0x0B => {
            let rp = RP_NAMES[((op >> 4) & 3) as usize];
            (format!("DEC {}", rp), 1)
        }
        _ if op & 0xC7 == 0xC6 => {
            let alu = ALU_NAMES[((op >> 3) & 7) as usize];
            if alu == "CP" {
                (format!("CP {}", hex8(b1)), 2)
            } else {
                (format!("{} A,{}", alu, hex8(b1)), 2)
            }
        }
        _ => (format!(".byte {}", hex8(op)), 1),
    }
}
