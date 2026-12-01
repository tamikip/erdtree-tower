//! 仿身泪滴 +11～+39 召出来空手：游戏写死了「召唤参数是 20700000（原版仿身泪滴）」才复制召唤者的装备和属性。
//! eldenring.exe 里只有两处 `cmp dword [..], 0x13bdb60`（2.7.2.0 / 日区 2.7.2.1 同址）：
//!   A（0x4bc464）：生成召唤物时扫这一组召唤参数（[rax+0x50] 是行号），命中才打开「复制召唤者」；
//!   B（0x4b7a47）：查某个召唤物所在的组（[rcx+0x1c] 是行号）是不是仿身泪滴。
//! 爬塔的调灵把 +11～+39 生成成新的召唤参数行（SpiritLevelAssets：1500000000 + 骨灰序号 × 40000 + …），这些行过不了这两处判断。
//! 做法照暗黑重铸 gear/ashes/mimic.rs（已获授权）：把两处 cmp（7 字节）换成跳到旁边一小段中转，中转里先比原来的 20700000，
//! 再逐个比爬塔的仿身泪滴行，命中跳回原来 je 的去处，否则跳回下一条。je 本身不动，入口用对齐的 16 字节原子写换掉。
//! 爬塔的仿身泪滴行在运行时从 BuddyParam 里找：NPC 参数与 20700000 那一行相同、编号在 1500000000～1599999999（调灵生成的那一段）。

use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering};

use eldenring::cs::{BuddyParam, SoloParamRepository};
use fromsoftware_shared::FromStatic;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn VirtualAlloc(address: *mut c_void, size: usize, allocation: u32, protection: u32) -> *mut c_void;
    fn VirtualProtect(address: *const c_void, size: usize, protection: u32, old: *mut u32) -> i32;
    fn FlushInstructionCache(process: *mut c_void, address: *const c_void, size: usize) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
}

/// 0 没装、1 装好了、2 装不了（不再重试）
static STATE: AtomicU8 = AtomicU8::new(0);

/// 原版仿身泪滴的召唤参数行
const MIMIC_ROW: u32 = 20_700_000;
/// 爬塔调灵 +11～+39 生成的召唤参数行（SpiritLevelAssets）；1600000000 起是自制骨灰，不算
const TOWER_LEVEL_ROWS: std::ops::Range<u32> = 1_500_000_000..1_600_000_000;
/// 一段中转最多比几行（每行 13 字节，一段 0x800）
const MAX_ROWS: usize = 120;
const CAVE: usize = 0x800;

struct Site {
    name: &'static str,
    /// 特征码所在 RVA（2.7.2.0）和特征码；cmp 在特征码里的位置
    rva: usize,
    sig: &'static [u8],
    at: usize,
    /// cmp 指令 0x81 后面的 ModRM + disp8：A = 78 50（[rax+0x50]），B = 79 1c（[rcx+0x1c]）
    modrm: [u8; 2],
}

const SITES: [Site; 2] = [
    Site {
        name: "spawn",
        rva: 0x4bc464,
        sig: &[0x81, 0x78, 0x50, 0x60, 0xdb, 0x3b, 0x01, 0x74, 0x0a, 0x48, 0x8b, 0x00, 0x49, 0x3b, 0xc6, 0x75, 0xef, 0xeb, 0x04],
        at: 0,
        modrm: [0x78, 0x50],
    },
    Site {
        name: "lookup",
        rva: 0x4b7a41,
        sig: &[0x4c, 0x39, 0x41, 0x10, 0x75, 0x09, 0x81, 0x79, 0x1c, 0x60, 0xdb, 0x3b, 0x01, 0x74, 0x58, 0x48, 0x8b, 0x09, 0x48, 0x3b, 0xca, 0x75, 0xe9],
        at: 6,
        modrm: [0x79, 0x1c],
    },
];

/// 一处的中转：原来那一行和爬塔的每一行逐个 `cmp dword [字段], 行号; je 命中`，都不是就跳回 miss
fn cave(modrm: [u8; 2], rows: &[u32], hit: usize, miss: usize) -> Vec<u8> {
    let mut c = Vec::new();
    let mut jes = Vec::new();
    for id in std::iter::once(MIMIC_ROW).chain(rows.iter().copied()) {
        c.extend([0x81, modrm[0], modrm[1]]);
        c.extend(id.to_le_bytes());
        c.extend([0x0f, 0x84, 0, 0, 0, 0]);
        jes.push(c.len());
    }
    c.extend([0xff, 0x25, 0, 0, 0, 0]);
    c.extend((miss as u64).to_le_bytes());
    let hit_at = c.len();
    c.extend([0xff, 0x25, 0, 0, 0, 0]);
    c.extend((hit as u64).to_le_bytes());
    for j in jes {
        c[j - 4..j].copy_from_slice(&((hit_at - j) as i32).to_le_bytes());
    }
    c
}

/// 在 near 附近 ±1.5 GB 内申请一页可执行内存（中转要能被 jmp rel32 够到）
fn alloc_near(near: usize) -> Option<usize> {
    const GRAN: usize = 0x10000;
    const RANGE: usize = 0x6000_0000;
    let start = near & !(GRAN - 1);
    for step in 1..RANGE / GRAN {
        for candidate in [start.checked_sub(step * GRAN), start.checked_add(step * GRAN)].into_iter().flatten() {
            let p = unsafe { VirtualAlloc(candidate as *mut c_void, 0x1000, 0x3000, 0x40) };
            if !p.is_null() {
                return Some(p as usize);
            }
        }
    }
    None
}

/// 对齐的 16 字节比较交换（lock cmpxchg16b）。rbx 不能当操作数，先和新值低 8 字节互换、用完换回；地址固定放 rdi
unsafe fn cas16(at: *mut u8, old: [u8; 16], new: [u8; 16]) -> bool {
    let (o, n) = (u128::from_le_bytes(old), u128::from_le_bytes(new));
    let r: u64;
    unsafe {
        std::arch::asm!(
            "xchg {nlo}, rbx",
            "lock cmpxchg16b xmmword ptr [rdi]",
            "sete cl",
            "mov rbx, {nlo}",
            nlo = inout(reg) n as u64 => _,
            in("rdi") at,
            inout("rax") o as u64 => _,
            inout("rdx") (o >> 64) as u64 => _,
            inout("rcx") (n >> 64) as u64 => r,
            options(nostack),
        );
    }
    r & 0xff != 0
}

/// 把 at 处的 old 换成 new：同一个对齐的 16 字节里用原子写，否则普通写；原来的字节对不上就不改
fn write_code(at: usize, old: &[u8], new: &[u8]) -> Result<&'static str, String> {
    let (blk, off) = (at & !15, at & 15);
    let atomic = off + new.len() <= 16 && std::arch::is_x86_feature_detected!("cmpxchg16b");
    let mut prot = 0u32;
    if unsafe { VirtualProtect(blk as *const c_void, 32, 0x40, &mut prot) } == 0 {
        return Err("VirtualProtect failed".into());
    }
    let result = (|| {
        if atomic {
            for _ in 0..100 {
                let cur: [u8; 16] = unsafe { std::ptr::read_volatile(blk as *const [u8; 16]) };
                if &cur[off..off + old.len()] != old {
                    return Err("bytes already changed by someone else".to_string());
                }
                let mut next = cur;
                next[off..off + new.len()].copy_from_slice(new);
                if unsafe { cas16(blk as *mut u8, cur, next) } {
                    return Ok("atomic");
                }
            }
            Err("atomic write kept failing".to_string())
        } else {
            let cur = unsafe { std::slice::from_raw_parts(at as *const u8, old.len()) };
            if cur != old {
                return Err("bytes already changed by someone else".to_string());
            }
            unsafe { std::ptr::copy_nonoverlapping(new.as_ptr(), at as *mut u8, new.len()) };
            Ok("plain")
        }
    })();
    unsafe {
        let _ = VirtualProtect(blk as *const c_void, 32, prot, &mut prot);
        let _ = FlushInstructionCache(GetCurrentProcess(), blk as *const c_void, 32);
    }
    result
}

/// 爬塔的仿身泪滴召唤参数行（升序）
fn tower_rows(params: &SoloParamRepository) -> Option<Vec<u32>> {
    let npc = params.get::<BuddyParam>(MIMIC_ROW)?.npc_param_id();
    let mut rows: Vec<u32> = params
        .rows::<BuddyParam>()
        .filter(|(id, row)| TOWER_LEVEL_ROWS.contains(id) && row.npc_param_id() == npc)
        .map(|(id, _)| id)
        .collect();
    rows.sort_unstable();
    Some(rows)
}

/// 参数就绪后调（每帧调也没关系，装过一次就直接返回）
pub fn install() {
    if STATE.load(Ordering::Relaxed) != 0 {
        return;
    }
    let Ok(params) = (unsafe { SoloParamRepository::instance() }) else { return };
    let Some(rows) = tower_rows(params) else { return };
    let result = (|| -> Result<String, String> {
        if rows.is_empty() {
            return Err("no tower Mimic Tear summon rows".into());
        }
        if rows.len() > MAX_ROWS {
            return Err(format!("too many tower Mimic Tear rows: {}", rows.len()));
        }
        let base = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
        let mut at = Vec::new();
        for site in &SITES {
            at.push(crate::items::checked_function(site.rva, site.sig)? + site.at);
        }
        let block = alloc_near(at[0]).ok_or("no memory near the executable")?;
        let mut done = Vec::new();
        for (k, (site, &p)) in SITES.iter().zip(&at).enumerate() {
            // cmp（7）+ je rel8（2）：命中去 p + 9 + rel8，没命中接着 p + 9
            let rel8 = unsafe { *((p + 8) as *const i8) } as isize;
            let (hit, miss) = ((p + 9).wrapping_add_signed(rel8), p + 9);
            let code = cave(site.modrm, &rows, hit, miss);
            let c = block + CAVE * k;
            let rel = c as isize - (p as isize + 5);
            let rel = i32::try_from(rel).map_err(|_| "cave out of jump range")?;
            let old: [u8; 7] = unsafe { std::ptr::read(p as *const [u8; 7]) };
            let mut patch = [0x90u8; 7];
            patch[0] = 0xe9;
            patch[1..5].copy_from_slice(&rel.to_le_bytes());
            unsafe {
                std::ptr::copy_nonoverlapping(code.as_ptr(), c as *mut u8, code.len());
                let _ = FlushInstructionCache(GetCurrentProcess(), c as *const c_void, code.len());
            }
            let how = write_code(p, &old, &patch)?;
            done.push(format!("{} exe+{:#x} ({how})", site.name, p - base));
        }
        Ok(done.join(", "))
    })();
    match result {
        Ok(sites) => {
            STATE.store(1, Ordering::Relaxed);
            crate::log(format!(
                "Mimic Tear copy check extended: {sites}; rows {MIMIC_ROW} + {} tower rows {:?}..{:?}",
                rows.len(),
                rows.first(),
                rows.last()
            ));
        }
        Err(error) => {
            STATE.store(2, Ordering::Relaxed);
            crate::log(format!("Mimic Tear copy check not extended: {error}; Mimic Tear +11 and above keep default gear"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cave_compares_vanilla_then_tower_rows_and_jumps_back() {
        let rows = [1_500_120_000, 1_500_121_000];
        let c = cave(SITES[0].modrm, &rows, 0x1111_2222_3333, 0x4444_5555_6666);
        assert_eq!(c.len(), 3 * 13 + 28);
        for (k, id) in [MIMIC_ROW, rows[0], rows[1]].into_iter().enumerate() {
            let at = 13 * k;
            assert_eq!(&c[at..at + 3], &[0x81, 0x78, 0x50]);
            assert_eq!(u32::from_le_bytes(c[at + 3..at + 7].try_into().unwrap()), id);
            assert_eq!(&c[at + 7..at + 9], &[0x0f, 0x84]);
            let to = at + 13 + i32::from_le_bytes(c[at + 9..at + 13].try_into().unwrap()) as usize;
            assert_eq!(to, c.len() - 14, "je goes to the hit jump");
        }
        assert_eq!(u64::from_le_bytes(c[c.len() - 8..].try_into().unwrap()), 0x1111_2222_3333);
        assert_eq!(u64::from_le_bytes(c[c.len() - 22..c.len() - 14].try_into().unwrap()), 0x4444_5555_6666);
        assert_eq!(&cave(SITES[1].modrm, &[1], 3, 4)[..3], &[0x81, 0x79, 0x1c]);
        assert!(13 * (MAX_ROWS + 1) + 28 <= CAVE, "one cave fits");
    }

    #[test]
    fn signatures_hold_the_mimic_row_compare() {
        for site in &SITES {
            let cmp = &site.sig[site.at..site.at + 7];
            assert_eq!(&cmp[..3], &[0x81, site.modrm[0], site.modrm[1]]);
            assert_eq!(u32::from_le_bytes(cmp[3..7].try_into().unwrap()), MIMIC_ROW);
            assert_eq!(site.sig[site.at + 7], 0x74, "je rel8 follows the compare");
            let p = site.rva + site.at;
            assert!(p % 16 + 7 <= 16, "{p:#x} fits one aligned 16-byte block");
        }
    }

    #[test]
    fn atomic_write_only_touches_the_compare() {
        #[repr(C, align(16))]
        struct Buf([u8; 48]);
        let mut b = Buf([0u8; 48]);
        for (i, x) in b.0.iter_mut().enumerate() {
            *x = i as u8;
        }
        let base = b.0.as_mut_ptr() as usize;
        let old: Vec<u8> = (7..14).collect();
        let new = [0xe9, 1, 2, 3, 4, 0x90, 0x90];
        assert_eq!(write_code(base + 7, &old, &new), Ok("atomic"));
        assert_eq!(&b.0[7..14], &new);
        assert_eq!(&b.0[..7], &[0, 1, 2, 3, 4, 5, 6]);
        assert!(write_code(base + 7, &old, &new).is_err(), "already patched");
    }
}
