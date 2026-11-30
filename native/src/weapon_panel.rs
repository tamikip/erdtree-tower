//! 武器面板增强（移植自 xp271/darkforge 的 scaling.rs 与 castpanel.rs，已获作者授权）：
//! 1. 武器补正显示具体数值：将面板格式化函数的格式码 0x64（S/A/B/C/D/E 分档）改为与格式码 1 相同的 `%.0f` 整数输出（<1 仍显示 "-"）。
//! 2. 能施法的近战武器（如卡利亚魔法剑）面板显示「魔法加成 / 祷告加成」：在面板布局类型函数的近战默认分支（19）处插入跳转，
//!    根据武器参数 `enableMagic`（+0x105 bit7）/ `enableMiracle`（+0x106 bit1）切换为法杖布局（21）或圣印记布局（22）。

use std::ffi::c_void;

use super::items::aob_scan_unique;

const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const MEM_COMMIT_RESERVE: u32 = 0x3000;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetCurrentProcess() -> *mut c_void;
    fn VirtualAlloc(address: *mut c_void, size: usize, allocation: u32, protection: u32) -> *mut c_void;
    fn VirtualProtect(address: *const c_void, size: usize, new_protect: u32, old_protect: *mut u32) -> i32;
    fn FlushInstructionCache(process: *mut c_void, base_address: *const c_void, size: usize) -> i32;
}

const fn b(x: u8) -> Option<u8> { Some(x) }
const W: Option<u8> = None;

/// cmp ax,0x64；jne 下一种格式；comiss xmm6,[S门槛]；jb +0x0C；mov edx,11321(S)；call 造文字；jmp 出口
const GRADE: [Option<u8>; 31] = [
    b(0x66), b(0x83), b(0xF8), b(0x64), b(0x0F), b(0x85), W, W, W, W, b(0x0F), b(0x2F), b(0x35), W, W, W, W, b(0x72), b(0x0C),
    b(0xBA), b(0x39), b(0x2C), b(0x00), b(0x00), b(0xE8), W, W, W, W, b(0xEB), W,
];
/// 最后一档：comiss xmm6,[1.0]；jb "-"
const LAST: [Option<u8>; 9] = [b(0x0F), b(0x2F), b(0x35), W, W, W, W, b(0x0F), b(0x82)];
/// 格式码 1 印整数分支：lea rdx,["%.0f"]；call 印字；jmp 出口；cmp ax,2
const FMT0: [Option<u8>; 21] = [
    b(0x48), b(0x8D), b(0x15), W, W, W, W, b(0xE8), W, W, W, W, b(0xE9), W, W, W, W, b(0x66), b(0x83), b(0xF8), b(0x02),
];
const SCALING_PATCH_LEN: usize = 39;

/// 面板布局类型函数：读 weaponCategory -> 跳表 -> 类别 8 施法判断 -> mov eax,0x14 / 0x13 两支（145 字节）
const CAST_PANEL_PAT: &str = "48 8b 4d d8 48 85 c9 74 07 0f b6 99 e6 00 00 00 0f b6 c3 83 c0 f8 83 f8 06 77 ?? 48 98 48 8d 15 ?? ?? ?? ?? \
                              8b 84 82 ?? ?? ?? ?? 48 03 c2 ff e0 b8 17 00 00 00 e9 ?? ?? ?? ?? b8 1c 00 00 00 e9 ?? ?? ?? ?? b8 1d 00 00 00 \
                              e9 ?? ?? ?? ?? 48 85 c9 74 20 80 b9 05 01 00 00 80 73 17 0f b6 81 06 01 00 00 d0 e8 24 01 74 0a b8 16 00 00 00 \
                              e9 ?? ?? ?? ?? b8 15 00 00 00 e9 ?? ?? ?? ?? b8 14 00 00 00 e9 ?? ?? ?? ?? b8 13 00 00 00 e9 ?? ?? ?? ??";
/// 「mov eax,0x13（近战武器）；jmp 出口」在 CAST_PANEL_PAT 里的偏移
const CAST_DEFAULT_OFF: usize = 135;

fn parse_pattern(pat: &str) -> Vec<Option<u8>> {
    pat.split_whitespace()
        .map(|t| if t == "??" { None } else { u8::from_str_radix(t, 16).ok() })
        .collect()
}

fn matches_at(at: usize, pat: &[Option<u8>]) -> bool {
    pat.iter().enumerate().all(|(j, p)| p.is_none_or(|x| unsafe { *((at + j) as *const u8) } == x))
}

/// at 处 4 字节相对位移、指令在 end 结束 -> 目标地址
fn rel_target(at: usize, end: usize) -> usize {
    (end as isize + unsafe { (at as *const i32).read_unaligned() } as isize) as usize
}

fn rel32(dst: usize, end: usize) -> Result<[u8; 4], String> {
    let diff = dst as isize - end as isize;
    i32::try_from(diff)
        .map(i32::to_le_bytes)
        .map_err(|_| format!("相对跳转超出 rel32 范围（{diff:#x}）"))
}

/// 生成补正分支就地补丁（39 字节）：< 1.0 跳回 "-"，否则按 Win64 可变参数约定调用原版 "%.0f" 印字并跳回共用出口
fn build_scaling_patch(p: usize, one: usize, dash: usize, fmt: usize, print: usize, end: usize) -> Result<[u8; SCALING_PATCH_LEN], String> {
    let mut code = Vec::with_capacity(SCALING_PATCH_LEN);
    code.extend([0x0F, 0x2F, 0x35]);
    code.extend(rel32(one, p + 7)?); // comiss xmm6, [1.0]
    code.extend([0x0F, 0x82]);
    code.extend(rel32(dash, p + 13)?); // jb "-"
    code.extend([0xF3, 0x0F, 0x5A, 0xD6]); // cvtss2sd xmm2, xmm6
    code.extend([0x66, 0x49, 0x0F, 0x7E, 0xD0]); // movq r8, xmm2
    code.extend([0x48, 0x8D, 0x15]);
    code.extend(rel32(fmt, p + 29)?); // lea rdx, ["%.0f"]
    code.push(0xE8);
    code.extend(rel32(print, p + 34)?); // call print
    code.push(0xE9);
    code.extend(rel32(end, p + 39)?); // jmp end
    code.try_into().map_err(|_| "补正补丁长度不匹配".into())
}

/// 生成施法近战面板中转代码（56 字节）：rcx = EquipParamWeapon*
/// 能施魔法 -> 21（法杖布局），能施祷告 -> 22（圣印记布局），否则 19（近战布局），最后绝对跳回原出口
fn build_cast_cave(exit: usize) -> [u8; 56] {
    let mut c = [0u8; 56];
    let head: [u8; 48] = [
        0x48, 0x85, 0xC9, // test rcx, rcx
        0x74, 0x20, // jz default (offset 37)
        0x80, 0xB9, 0x05, 0x01, 0x00, 0x00, 0x80, // cmp byte [rcx+0x105], 0x80 (bit7 = enableMagic)
        0x72, 0x07, // jb check_miracle (offset 21)
        0xB8, 0x15, 0x00, 0x00, 0x00, // mov eax, 21
        0xEB, 0x15, // jmp exit (offset 42)
        0xF6, 0x81, 0x06, 0x01, 0x00, 0x00, 0x02, // test byte [rcx+0x106], 0x02 (bit1 = enableMiracle)
        0x74, 0x07, // jz default (offset 37)
        0xB8, 0x16, 0x00, 0x00, 0x00, // mov eax, 22
        0xEB, 0x05, // jmp exit (offset 42)
        0xB8, 0x13, 0x00, 0x00, 0x00, // default: mov eax, 19
        0xFF, 0x25, 0x00, 0x00, 0x00, 0x00, // exit: jmp [rip+0]
    ];
    c[..48].copy_from_slice(&head);
    c[48..56].copy_from_slice(&(exit as u64).to_le_bytes());
    c
}

/// 在 target 附近 ±2GB 内申请一页可执行内存，确保 5 字节相对跳转（E9 rel32）可达
fn alloc_near(target: usize) -> Option<usize> {
    let base = target & !0xFFFF;
    for k in 1..0x7000usize {
        for addr in [base.wrapping_sub(k * 0x10000), base.wrapping_add(k * 0x10000)] {
            if addr < 0x10000 {
                continue;
            }
            if i32::try_from(addr as isize - (target as isize + 5)).is_err() {
                continue;
            }
            let p = unsafe { VirtualAlloc(addr as *mut c_void, 0x1000, MEM_COMMIT_RESERVE, PAGE_EXECUTE_READWRITE) };
            if !p.is_null() {
                let got = p as usize;
                if i32::try_from(got as isize - (target as isize + 5)).is_ok() {
                    return Some(got);
                }
            }
        }
    }
    None
}

unsafe fn patch_bytes(dst: usize, bytes: &[u8]) -> Result<(), String> {
    let mut old = 0u32;
    if unsafe { VirtualProtect(dst as *const c_void, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        return Err("修改内存保护失败".into());
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst as *mut u8, bytes.len());
        let mut ignored = 0u32;
        let _ = VirtualProtect(dst as *const c_void, bytes.len(), old, &mut ignored);
        let _ = FlushInstructionCache(GetCurrentProcess(), dst as *const c_void, bytes.len());
    }
    Ok(())
}

fn install_scaling_numbers() -> Result<usize, String> {
    let g = aob_scan_unique(&GRADE).map_err(|e| format!("查找补正分支失败：{e}"))?;
    let p = g + 10;
    let next = rel_target(g + 6, g + 10);
    let end = (g as isize + 31 + unsafe { *((g + 30) as *const i8) } as isize) as usize;
    let last = (p..p + 0xA0).find(|&a| matches_at(a, &LAST)).ok_or("未找到补正末档(1.0)")?;
    let one = rel_target(last + 3, last + 7);
    let dash = rel_target(last + 9, last + 13);
    let f = (g.saturating_sub(0x400)..g).rev().find(|&a| matches_at(a, &FMT0)).ok_or("未找到整数格式分支")?;
    let fmt = rel_target(f + 3, f + 7);
    let print = rel_target(f + 8, f + 12);
    let fmt_str: Vec<u16> = (0..5).map(|k| unsafe { *((fmt + 2 * k) as *const u16) }).collect();
    if fmt_str != "%.0f\0".encode_utf16().collect::<Vec<_>>() || p + SCALING_PATCH_LEN > next || unsafe { *(one as *const f32) } != 1.0 {
        return Err("补正分支核对失败".into());
    }
    let code = build_scaling_patch(p, one, dash, fmt, print, end)?;
    unsafe { patch_bytes(p, &code)? };
    Ok(p)
}

fn install_cast_panel() -> Result<usize, String> {
    let pat = parse_pattern(CAST_PANEL_PAT);
    let hit = aob_scan_unique(&pat).map_err(|e| format!("查找面板类型函数失败：{e}"))?;
    let target = hit + CAST_DEFAULT_OFF;
    let orig = unsafe { std::slice::from_raw_parts(target as *const u8, 10) };
    if orig[..6] != [0xB8, 0x13, 0x00, 0x00, 0x00, 0xE9] {
        return Err("近战默认分支字节不匹配（可能已被其他模组修改）".into());
    }
    let rel = i32::from_le_bytes([orig[6], orig[7], orig[8], orig[9]]);
    let exit = (target + 10).wrapping_add_signed(rel as isize);
    let block = alloc_near(target).ok_or("无法在附近分配中转内存")?;
    let cave = build_cast_cave(exit);
    let jmp_rel = rel32(block, target + 5)?;
    let mut jmp = [0xE9u8, 0, 0, 0, 0];
    jmp[1..5].copy_from_slice(&jmp_rel);
    unsafe {
        std::ptr::copy_nonoverlapping(cave.as_ptr(), block as *mut u8, cave.len());
        let _ = FlushInstructionCache(GetCurrentProcess(), block as *const c_void, cave.len());
        patch_bytes(target, &jmp)?;
    }
    Ok(target)
}

pub fn install() {
    let base = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    match std::panic::catch_unwind(install_scaling_numbers) {
        Ok(Ok(addr)) => super::log(format!("Weapon scaling numbers installed: eldenring.exe+{:#x}", addr.saturating_sub(base))),
        Ok(Err(error)) => super::log(format!("Weapon scaling numbers unavailable: {error}")),
        Err(_) => super::log("Weapon scaling numbers unavailable: unexpected panic"),
    }
    match std::panic::catch_unwind(install_cast_panel) {
        Ok(Ok(addr)) => super::log(format!("Melee catalyst panel installed: eldenring.exe+{:#x}", addr.saturating_sub(base))),
        Ok(Err(error)) => super::log(format!("Melee catalyst panel unavailable: {error}")),
        Err(_) => super::log("Melee catalyst panel unavailable: unexpected panic"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_patch_bytes_and_rel32_displacements_are_exact() {
        let p = 0x14080_1000usize;
        let one = 0x14200_0040usize;
        let dash = 0x14080_10B0usize;
        let fmt = 0x14200_0100usize;
        let print = 0x14060_2000usize;
        let end = 0x14080_1120usize;
        let code = build_scaling_patch(p, one, dash, fmt, print, end).unwrap();
        let decode_rel = |off: usize, instr_end: usize| -> usize {
            let disp = i32::from_le_bytes(code[off..off + 4].try_into().unwrap()) as isize;
            (p + instr_end).wrapping_add_signed(disp)
        };
        assert_eq!(&code[0..3], &[0x0F, 0x2F, 0x35]);
        assert_eq!(decode_rel(3, 7), one);
        assert_eq!(&code[7..9], &[0x0F, 0x82]);
        assert_eq!(decode_rel(9, 13), dash);
        assert_eq!(&code[13..22], &[0xF3, 0x0F, 0x5A, 0xD6, 0x66, 0x49, 0x0F, 0x7E, 0xD0]);
        assert_eq!(&code[22..25], &[0x48, 0x8D, 0x15]);
        assert_eq!(decode_rel(25, 29), fmt);
        assert_eq!(code[29], 0xE8);
        assert_eq!(decode_rel(30, 34), print);
        assert_eq!(code[34], 0xE9);
        assert_eq!(decode_rel(35, 39), end);
    }

    #[test]
    fn cast_panel_pattern_shape_matches_melee_branch() {
        let p = parse_pattern(CAST_PANEL_PAT);
        assert_eq!(p.len(), 145);
        assert_eq!(
            &p[CAST_DEFAULT_OFF..CAST_DEFAULT_OFF + 6],
            &[Some(0xB8), Some(0x13), Some(0), Some(0), Some(0), Some(0xE9)]
        );
    }

    #[test]
    fn cast_panel_cave_jumps_land_on_expected_blocks() {
        let exit = 0x14084_7999usize;
        let c = build_cast_cave(exit);
        let land = |at: usize| at + 2 + c[at + 1] as usize;
        let (default_at, check_miracle, out_at) = (37, 21, 42);
        assert_eq!(&c[default_at..default_at + 5], &[0xB8, 0x13, 0, 0, 0]);
        assert_eq!(&c[check_miracle..check_miracle + 2], &[0xF6, 0x81]);
        assert_eq!(&c[out_at..out_at + 2], &[0xFF, 0x25]);
        assert_eq!(land(3), default_at);
        assert_eq!(land(12), check_miracle);
        assert_eq!(land(19), out_at);
        assert_eq!(land(28), default_at);
        assert_eq!(land(35), out_at);
        assert_eq!(&c[14..19], &[0xB8, 0x15, 0, 0, 0]);
        assert_eq!(&c[30..35], &[0xB8, 0x16, 0, 0, 0]);
        assert_eq!(u64::from_le_bytes(c[48..56].try_into().unwrap()), exit as u64);
    }

    #[test]
    fn aob_pattern_scanner_handles_wildcards_uniqueness_and_misses() {
        use crate::items::find_unique_pattern;
        let hay = [0x10, 0x48, 0x8B, 0xAA, 0x05, 0x90, 0x48, 0x8B, 0xBB, 0x06];
        assert_eq!(find_unique_pattern(&hay, &[b(0x48), b(0x8B), W, b(0x05)]), Ok(Some(1)));
        assert_eq!(find_unique_pattern(&hay, &[b(0x48), b(0x8B), W, b(0x06)]), Ok(Some(6)));
        assert_eq!(find_unique_pattern(&hay, &[b(0x48), b(0x8B), W]), Err(()));
        assert_eq!(find_unique_pattern(&hay, &[b(0xFF), W]), Ok(None));
    }
}
