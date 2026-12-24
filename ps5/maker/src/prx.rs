//! turns ps5-native-tool's linked app into a library the PS5 can load at run time, and checks it is well formed: a
//! malformed library can take the whole console down, so nothing that fails here is ever handed to the player

const GOT: u64 = 3;

fn u16_at(d: &[u8], at: usize) -> u16 { u16::from_le_bytes(d[at..at + 2].try_into().unwrap()) }
fn u32_at(d: &[u8], at: usize) -> u32 { u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) }
fn u64_at(d: &[u8], at: usize) -> u64 { u64::from_le_bytes(d[at..at + 8].try_into().unwrap()) }
fn put32(d: &mut [u8], at: usize, v: u32) { d[at..at + 4].copy_from_slice(&v.to_le_bytes()) }
fn put64(d: &mut [u8], at: usize, v: u64) { d[at..at + 8].copy_from_slice(&v.to_le_bytes()) }

#[derive(Clone, Copy)]
struct Header { at: usize, kind: u32, flags: u32, offset: u64, address: u64, file: u64, memory: u64 }

fn headers(d: &[u8]) -> Vec<Header> {
    (0..u16_at(d, 0x38) as usize)
        .map(|i| 0x40 + i * 0x38)
        .map(|at| Header { at, kind: u32_at(d, at), flags: u32_at(d, at + 4), offset: u64_at(d, at + 8), address: u64_at(d, at + 16), file: u64_at(d, at + 32), memory: u64_at(d, at + 40) })
        .collect()
}

/// each dynamic entry's tag and where it is in the file
fn dynamic(d: &[u8], all: &[Header]) -> Result<Vec<(u64, usize)>, String> {
    let h = all.iter().find(|h| h.kind == 2).ok_or("no dynamic section")?;
    Ok((0..h.file as usize).step_by(16).map(|i| h.offset as usize + i).map(|at| (u64_at(d, at), at)).collect())
}

pub fn make_library(d: &mut [u8]) -> Result<(), String> {
    if &d[..4] != b"\x7fELF" || u16_at(d, 0x10) != 0xFE10 { return Err("not a PS5 executable".into()); }
    let all = headers(d);
    let tags = dynamic(d, &all)?;
    let tag = |t: u64| tags.iter().find(|(tag, _)| *tag == t).map(|(_, at)| *at).ok_or(format!("no dynamic entry {t:#x}"));
    d[0x10..0x12].copy_from_slice(&0xFE18u16.to_le_bytes());
    put64(d, 0x18, 0);
    // a module parameter in place of the process one
    let h = all.iter().find(|h| h.kind == 0x6100_0001).ok_or("no process parameter")?;
    let at = h.offset as usize;
    put64(d, at, 0x20);
    for (i, v) in [0x3C13_F4BF, 3, 0x0805_0001, 0x0200_0009, 1, 0].into_iter().enumerate() { put32(d, at + 8 + i * 4, v); }
    put32(d, h.at, 0x6100_0002);
    put64(d, h.at + 32, 0x20);
    put64(d, h.at + 40, 0x20);
    // no debugger entry in a library, its name goes there
    let name = u64_at(d, tag(0x6100_0041)? + 8);
    let debug = tag(21)?;
    put64(d, debug, 14);
    put64(d, debug + 8, name);
    let info = tag(0x6100_0043)? + 8;
    let low = u64_at(d, info) & 0xFFFF_FFFF;
    put64(d, info, low | 0x0101 << 32);
    Ok(())
}

pub fn check(d: &[u8]) -> Result<u64, String> {
    fn need(ok: bool, why: impl Into<String>) -> Result<(), String> { if ok { Ok(()) } else { Err(why.into()) } }
    need(&d[..4] == b"\x7fELF" && u16_at(d, 0x10) == 0xFE18, "not a library")?;
    let all = headers(d);
    let loads: Vec<Header> = all.iter().copied().filter(|h| h.kind == 1).collect();
    let mut end = 0;
    for h in &loads {
        need(h.offset % 0x4000 == h.address % 0x4000 && h.offset + h.file <= d.len() as u64 && h.file <= h.memory, "a segment is badly placed")?;
        need(h.address / 0x4000 * 0x4000 >= end || h.flags == 0, "two segments overlap")?;
        end = (h.address + h.memory).next_multiple_of(0x4000);
    }
    let inside = |at: u64, size: u64, write: bool| loads.iter().any(|h| h.address <= at && at + size <= h.address + h.memory && (!write || h.flags & 2 != 0));
    let place = |at: u64| loads.iter().find(|h| h.address <= at && at < h.address + h.file).map(|h| (h.offset + at - h.address) as usize).ok_or(format!("{at:#x} is not in the file"));
    let tags = dynamic(d, &all)?;
    let value = |t: u64| tags.iter().find(|(tag, _)| *tag == t).map(|(_, at)| u64_at(d, at + 8)).ok_or(format!("no dynamic entry {t:#x}"));
    let parameter = all.iter().find(|h| h.kind == 0x6100_0002).ok_or("no module parameter")?;
    let p = parameter.offset as usize;
    need(u64_at(d, p) == 0x20 && u32_at(d, p + 8) == 0x3C13_F4BF && u32_at(d, p + 16) != 0 && u32_at(d, p + 20) != 0, "the module parameter is wrong")?;
    // the PS5's loader writes two values of its own into the first three places of the GOT
    let got = value(GOT)?;
    need(inside(got, 24, true), "the loader has nowhere to write its two values")?;
    let clash = |at: u64, size: u64| at < got + 24 && got < at + size;
    need(!clash(parameter.address, 0x20), "the loader would write over the module parameter")?;
    let reserved = place(got)?;
    need(d[reserved..reserved + 24].iter().all(|b| *b == 0), "the loader's places are not empty")?;
    let (table, count, symbols) = (place(value(7)?)?, value(8)? / 24, value(0x6100_003F)? / 24);
    let mut relative = 0;
    for i in 0..count {
        let at = table + i as usize * 24;
        let (target, info, addend) = (u64_at(d, at), u64_at(d, at + 8), u64_at(d, at + 16));
        let (kind, symbol) = (info & 0xFFFF_FFFF, info >> 32);
        need(inside(target, 8, true) && !clash(target, 8) && !(target < parameter.address + 0x20 && parameter.address < target + 8), format!("relocation {i} is misplaced"))?;
        if kind == 8 {
            need(inside(addend, 0, false), format!("relocation {i} points outside"))?;
            need(relative == i, "the relative relocations don't come first")?;
            relative += 1;
        } else {
            need(matches!(kind, 1 | 6 | 7) && symbol > 0 && symbol < symbols, format!("relocation {i} is of an unknown kind"))?;
        }
    }
    need(value(0x6FFF_FFF9)? == relative, "the count of relative relocations is wrong")?;
    let start = value(12)?;
    need(start > 0 && inside(start, 1, false), "no start function")?;
    value(14)?;
    value(0x6100_0045)?;
    Ok(count)
}

/// the file with its length and a checksum at the end, by which the app knows it arrived whole
pub fn with_end(mut file: Vec<u8>) -> Vec<u8> {
    file.resize(file.len().next_multiple_of(8), 0);
    let hash = file.chunks_exact(8).fold(0xCBF2_9CE4_8422_2325u64, |hash, word| {
        let hash = (hash ^ u64::from_le_bytes(word.try_into().unwrap())).wrapping_mul(0x100_0000_01B3);
        hash ^ hash >> 32
    });
    let length = file.len() as u64;
    file.extend_from_slice(b"PS5GAME1");
    file.extend_from_slice(&length.to_le_bytes());
    file.extend_from_slice(&hash.to_le_bytes());
    file
}
