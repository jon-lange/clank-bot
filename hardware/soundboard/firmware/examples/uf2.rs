use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;

const PAGE: usize = 256;
const FLASH: usize = 0x1000_0000;
const RP2350: u32 = 0xe48b_ff59;
const FOR_A_NAMED_CHIP: u32 = 0x2000;

fn number(file: &[u8], at: usize, bytes: usize) -> Result<usize> {
    let part = file.get(at..at + bytes).context("the program is cut short")?;
    Ok(part.iter().rev().fold(0, |total, byte| total << 8 | usize::from(*byte)))
}

fn pages(program: &[u8]) -> Result<BTreeMap<usize, [u8; PAGE]>> {
    ensure!(program.starts_with(b"\x7fELF\x01\x01"), "this is not a program for the sound board");
    let (table, size, count) = (number(program, 28, 4)?, number(program, 42, 2)?, number(program, 44, 2)?);
    let mut pages = BTreeMap::new();
    for part in (0..count).map(|index| table + index * size) {
        let field = |index: usize| number(program, part + index * 4, 4);
        let (kind, from, to, length) = (field(0)?, field(1)?, field(3)?, field(4)?);
        if kind != 1 || length == 0 {
            continue;
        }
        ensure!(to >= FLASH, "part of the program is outside the board's storage");
        for (offset, byte) in program.get(from..from + length).context("the program is cut short")?.iter().enumerate() {
            let at = to + offset;
            pages.entry(at / PAGE * PAGE).or_insert([0; PAGE])[at % PAGE] = *byte;
        }
    }
    Ok(pages)
}

fn main() -> Result<()> {
    let paths: Vec<_> = std::env::args_os().skip(1).collect();
    let [program, drive_file] = paths.as_slice() else { anyhow::bail!("give the program, then the file to write") };
    let pages = pages(&std::fs::read(program)?)?;
    let mut file = Vec::with_capacity(pages.len() * 512);
    for (index, (address, page)) in pages.iter().enumerate() {
        let (address, index, count) = (u32::try_from(*address)?, u32::try_from(index)?, u32::try_from(pages.len())?);
        let mut block = Vec::with_capacity(512);
        for word in [0x0a32_4655, 0x9e5d_5157, FOR_A_NAMED_CHIP, address, 256, index, count, RP2350] {
            block.extend(word.to_le_bytes());
        }
        block.extend(page);
        block.resize(508, 0);
        block.extend(0x0ab1_6f30_u32.to_le_bytes());
        file.extend(block);
    }
    std::fs::write(drive_file, file)?;
    Ok(())
}
