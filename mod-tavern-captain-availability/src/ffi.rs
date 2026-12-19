use hooklet::windows::x86::replace_slice_rwx;
use log::{error, info};
use windows::Win32::System::{
    Diagnostics::Debug::{FlushInstructionCache, ReadProcessMemory},
    Threading::GetCurrentProcess,
};

// Below eight offers, jump straight
// to town selection instead of applying the fleet quota first.
const CHECKS: [u32; 2] = [0x4e272d, 0x4e274d];
const CHECK: &[u8] = b"\x83\x7c\x24\x10\x08\x7c\x13";
const SELECT_TOWN: &[u8] = b"\x8b\x46\x08\x33\xd2\xf7\x35";
const TARGET: usize = 0x79;
const DISPLACEMENT: u8 = (TARGET - CHECK.len()) as u8;

fn matches_scheduler(code: &[u8]) -> bool {
    code.starts_with(CHECK)
        && code.get(0x5f..0x66) == Some(b"\x7e\x18\x83\xf8\x01\x7e\x13")
        && code.get(TARGET..TARGET + SELECT_TOWN.len()) == Some(SELECT_TOWN)
}

#[no_mangle]
pub extern "C" fn start() -> u32 {
    let _ = log::set_logger(&win_dbg_logger::DEBUGGER_LOGGER);
    log::set_max_level(log::LevelFilter::Info);
    unsafe {
        let process = GetCurrentProcess();
        let mut code = [0; TARGET + SELECT_TOWN.len()];
        for address in CHECKS {
            if !ReadProcessMemory(process, address as _, code.as_mut_ptr().cast(), code.len(), None).as_bool() || !matches_scheduler(&code) {
                continue;
            }
            let operand = address + CHECK.len() as u32 - 1;
            if let Err(err) = replace_slice_rwx(operand, &[DISPLACEMENT]) {
                error!("Could not patch the captain quota at {operand:#x}: {err:?}");
                return 1;
            }
            if !FlushInstructionCache(process, Some(operand as _), 1).as_bool() {
                error!("Could not flush the instruction cache at {operand:#x}");
                return 1;
            }
            info!("Removed the tavern captain quota at {operand:#x}");
            return 0;
        }
    }
    error!("Unrecognized tavern scheduler, leaving the captain quota unchanged");
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_skips_the_quota_but_keeps_the_eight_town_check() {
        let mut code = [0; 128];
        code[..7].copy_from_slice(b"\x83\x7c\x24\x10\x08\x7c\x13");
        code[0x5f..0x66].copy_from_slice(b"\x7e\x18\x83\xf8\x01\x7e\x13");
        code[0x79..].copy_from_slice(b"\x8b\x46\x08\x33\xd2\xf7\x35");
        assert!(matches_scheduler(&code));
        assert_eq!(7 + DISPLACEMENT, 0x61 + code[0x60]);
        for index in [4, 6, 0x60, 0x79] {
            let mut changed = code;
            changed[index] ^= 1;
            assert!(!matches_scheduler(&changed));
        }
    }
}
