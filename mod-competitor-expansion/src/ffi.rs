use hooklet::windows::x86::{get_rel32_from_absolute, replace_slice_rwx, HookError};
use log::{debug, error};
use p3_api::{
    data::p3_ptr::P3Pointer,
    game_world::{GAME_WORLD_ADDRESS, GAME_WORLD_PTR},
    ships::ShipsPtr,
};
use std::{arch::naked_asm, mem, slice};

use crate::rules::{next_office, Competitor, Town, EFFECTIVE_OUTPUT};

/// `call 0x4de4f0` in the event loop: a competitor founds an office.
const OFFICE_EVENT_CALL: u32 = 0x4d8913;
const OFFICE_EVENT: u32 = 0x4de4f0;
/// `cmp esi, 6; jae` is the office limit. The mod does not patch it, because the whole function is
/// replaced. The bytes are only checked to be sure that this is the known executable.
const OFFICE_LIMIT: u32 = 0x4de56d;
const OFFICE_LIMIT_ORIGINAL: &[u8] = b"\x83\xfe\x06\x73\x18";

/// Part of the loop in the ship event that adds up the ships of all merchants.
///
/// ```text
///          original                        patched
/// 4de7ff   test cx, cx                     xor  edx, edx
/// 4de801                                   test cx, cx
/// 4de802   je   4de853  (player)
/// 4de804   test cl, 4                      je   4de85c  (player)
/// 4de806                                   test cl, 4
/// 4de807   jne  4de853  (town trader)
/// 4de809   xor  ecx, ecx                   jne  4de853  (town trader)
/// 4de80b   xor  edx, edx                   xor  ecx, ecx
/// 4de80d   competitor: edx = length of his ship list
/// 4de853   edx = merchant.ship_count
/// 4de85c   total += edx
/// ```
///
/// The player now adds 0 instead of his ship count. Everybody else is counted as before.
const SHIP_COUNT: u32 = 0x4de7ff;
const SHIP_COUNT_ORIGINAL: &[u8; 14] = b"\x66\x85\xc9\x74\x4f\xf6\xc1\x04\x75\x4a\x33\xc9\x33\xd2";
const SHIP_COUNT_PATCHED: &[u8; 14] = b"\x33\xd2\x66\x85\xc9\x74\x56\xf6\xc1\x04\x75\x48\x33\xc9";

/// End of the same loop: the competitor in ESI with EDX ships becomes the next buyer if he has the
/// fewest so far.
///
/// ```text
///          original                        patched
/// 4de841   cmp edx, [esp+0x2c]             call choose_buyer
/// 4de845   jae 4de85c
/// 4de847   mov edi, esi                    jmp  4de85c
/// 4de849   mov [esp+0x2c], edx             (not reached)
/// 4de84d   mov [esp+0x14], edi
/// 4de851   jmp 4de85c
/// ```
const CHOOSE_BUYER: u32 = 0x4de841;
const CHOOSE_BUYER_ORIGINAL: &[u8; 18] = b"\x3b\x54\x24\x2c\x73\x15\x8b\xfe\x89\x54\x24\x2c\x89\x7c\x24\x14\xeb\x09";
const CHOOSE_BUYER_END: u32 = 0x4de85c;

/// `get_office(merchant, town, create)`: returns the existing office or creates one.
const GET_OFFICE: u32 = 0x5308a0;

/// Until the next attempt if nobody can found an office, 21 days.
const OFFICE_RETRY: u32 = 0x1500;

const WORLD_BUSINESS_COUNT: u32 = 0x06;
const WORLD_MERCHANT_COUNT: u32 = 0x0a;
const WORLD_BUSINESSES: u32 = 0x70;
const MERCHANT_GOLD: u32 = 0x00;
/// 0 is the player, 1 a competitor. Town traders have [`TYPE_TOWN_TRADER`] set.
const MERCHANT_TYPE: u32 = 0x08;
const MERCHANT_FIRST_SHIP: u32 = 0x0e;
const SHIP_NEXT_OF_MERCHANT: u32 = 0x04;
const SHIP_STATUS: u32 = 0x134;
const STATUS_UNDER_CONSTRUCTION: u16 = 14;
const TYPE_PLAYER: u16 = 0;
const TYPE_TOWN_TRADER: u16 = 4;
const OFFICE_TOWN: u32 = 0x2c6;
const OFFICE_FIRST_BUSINESS: u32 = 0x2cc;
const TOWN_FLAGS: u32 = 0x76c;
const TOWN_MARKET_OPEN: u32 = 0x100;
/// Output of the 18 facilities the event looks at, starting with slot 3.
const TOWN_OUTPUTS: u32 = 0x878;
const TOWN_OUTPUT_COUNT: u32 = 18;
const TOWN_OUTPUT_STRIDE: u32 = 0x10;

/// One business type of one office.
#[repr(C)]
struct Business {
    _unknown_00: u32,
    workers: u16,
    _type_and_town: u16,
    next: u16,
    _max_workers: u16,
    /// Including businesses under construction.
    jobs: u16,
    _unknown_0e: u16,
    _production: f32,
}

#[repr(C)]
struct Event {
    due: u32,
    _unknown_04: [u8; 0x14],
}

/// The event queue at `0x6dd73c`, passed to every event function in ECX.
#[repr(C)]
struct EventQueue {
    events: *mut Event,
    _unknown_04: u32,
    current: u16,
}

/// Due time of the event that is being handled. Must be read again after calls into the game,
/// which may move the queue.
unsafe fn due_time(queue: *const EventQueue) -> *mut u32 {
    &raw mut (*(*queue).events.add((*queue).current.into())).due
}

fn is_competitor(merchant_type: u16) -> bool {
    merchant_type != TYPE_PLAYER && merchant_type & TYPE_TOWN_TRADER == 0
}

unsafe fn merchant_type(merchant: u16) -> u16 {
    GAME_WORLD_PTR.get_merchant(merchant).get(MERCHANT_TYPE)
}

unsafe fn read_competitors() -> Vec<Competitor> {
    let office_count = GAME_WORLD_PTR.get_offices_count();
    (0..GAME_WORLD_PTR.get(WORLD_MERCHANT_COUNT))
        .filter(|&merchant| is_competitor(merchant_type(merchant)))
        .map(|index| {
            let merchant = GAME_WORLD_PTR.get_merchant(index);
            let mut offices = Vec::new();
            let mut office_index = merchant.get_first_office_index();
            while office_index < office_count {
                let office = GAME_WORLD_PTR.get_office(office_index);
                offices.push(office.get(OFFICE_TOWN));
                office_index = office.get_next_office_of_merchant_index();
            }
            Competitor {
                merchant: index,
                gold: merchant.get(MERCHANT_GOLD),
                offices,
            }
        })
        .collect()
}

unsafe fn read_town(town_index: u8) -> Town {
    let office_count = GAME_WORLD_PTR.get_offices_count();
    let business_count: u16 = GAME_WORLD_PTR.get(WORLD_BUSINESS_COUNT);
    let businesses: *const Business = GAME_WORLD_PTR.get(WORLD_BUSINESSES);
    let ptr = GAME_WORLD_PTR.get_town(town_index);

    let mut town = Town {
        market_open: ptr.get::<u32>(TOWN_FLAGS) & TOWN_MARKET_OPEN != 0,
        effective_facilities: (0..TOWN_OUTPUT_COUNT)
            .filter(|slot| ptr.get::<u16>(TOWN_OUTPUTS + slot * TOWN_OUTPUT_STRIDE) > EFFECTIVE_OUTPUT)
            .count() as u32,
        ..Town::default()
    };
    let mut office_index = ptr.get_first_office_index();
    while office_index < office_count {
        let office = GAME_WORLD_PTR.get_office(office_index);
        town.offices += 1;
        if merchant_type(office.get_merchant_index()) != TYPE_PLAYER {
            let mut business_index: u16 = office.get(OFFICE_FIRST_BUSINESS);
            while business_index < business_count {
                let business = &*businesses.add(business_index.into());
                town.workers += u32::from(business.workers);
                town.jobs += u32::from(business.jobs);
                business_index = business.next;
            }
        }
        office_index = office.get_next_office_in_town_index();
    }
    town
}

/// Replaces the office event at `0x4de4f0`.
unsafe extern "thiscall" fn office_event(queue: *const EventQueue) {
    let competitors = read_competitors();
    let towns: Vec<Town> = (0..GAME_WORLD_PTR.get_towns_count() as u8).map(|town| read_town(town)).collect();

    let delay = match next_office(&competitors, &towns) {
        Some((merchant, town)) => {
            debug!("Merchant {merchant} founds an office in town {town}");
            let get_office: unsafe extern "thiscall" fn(u32, u32, u32, u32) -> u32 = mem::transmute(GET_OFFICE);
            get_office(GAME_WORLD_ADDRESS, merchant.into(), town.into(), 1);
            // The original waiting time: 40 to 52 days on a map with 24 original towns.
            (u32::from(merchant) + u32::from(town) + 120) * 72
        }
        None => OFFICE_RETRY,
    };
    *due_time(queue) += delay;
}

/// Called in the ship event for every competitor. The stack offsets are those of the original plus
/// the return address. Leaves EDX alone, the event adds it to the number of all ships afterwards.
#[unsafe(naked)]
unsafe extern "C" fn choose_buyer() {
    naked_asm!(
        "push edx",
        "push esi",
        "call {waits_for_ship}",
        "pop edx",
        "test eax, eax",
        "jne 2f",
        "cmp edx, [esp + 0x30]",
        "jae 2f",
        "mov edi, esi",
        "mov [esp + 0x30], edx",
        "mov [esp + 0x18], edi",
        "2:",
        "ret",
        waits_for_ship = sym waits_for_ship,
    )
}

/// Does the merchant still have a ship on order? Then he does not order another one.
unsafe extern "stdcall" fn waits_for_ship(merchant: u32) -> u32 {
    let ships = ShipsPtr::new();
    let mut index: u16 = GAME_WORLD_PTR.get_merchant(merchant as u16).get(MERCHANT_FIRST_SHIP);
    while let Some(ship) = ships.get_ship(index) {
        if ship.get::<u16>(SHIP_STATUS) == STATUS_UNDER_CONSTRUCTION {
            return 1;
        }
        index = ship.get(SHIP_NEXT_OF_MERCHANT);
    }
    0
}

unsafe fn matches(address: u32, expected: &[u8]) -> bool {
    slice::from_raw_parts(address as *const u8, expected.len()) == expected
}

fn call(address: u32, target: u32) -> [u8; 5] {
    let [a, b, c, d] = get_rel32_from_absolute(address, target);
    [0xe8, a, b, c, d]
}

fn choose_buyer_patch(target: u32) -> [u8; 7] {
    let [a, b, c, d, e] = call(CHOOSE_BUYER, target);
    [a, b, c, d, e, 0xeb, (CHOOSE_BUYER_END - CHOOSE_BUYER - 7) as u8]
}

unsafe fn install() -> Result<(), HookError> {
    replace_slice_rwx(SHIP_COUNT, SHIP_COUNT_PATCHED)?;
    replace_slice_rwx(CHOOSE_BUYER, &choose_buyer_patch(choose_buyer as *const () as u32))?;
    replace_slice_rwx(OFFICE_EVENT_CALL, &call(OFFICE_EVENT_CALL, office_event as *const () as u32))?;
    Ok(())
}

#[no_mangle]
pub unsafe extern "C" fn start() -> u32 {
    p3_api::mods::init_mod();

    if !matches(OFFICE_EVENT_CALL, &call(OFFICE_EVENT_CALL, OFFICE_EVENT))
        || !matches(OFFICE_LIMIT, OFFICE_LIMIT_ORIGINAL)
        || !matches(CHOOSE_BUYER, CHOOSE_BUYER_ORIGINAL)
        || !matches(SHIP_COUNT, SHIP_COUNT_ORIGINAL)
    {
        error!("Unsupported executable");
        return 1;
    }
    if let Err(e) = install() {
        error!("Failed to deploy patch: {e:?}");
        return 2;
    }
    debug!("Competitor expansion installed");
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_competitors_expand() {
        assert!(is_competitor(1));
        // Town traders are created as 5 or 7, depending on a flag of their town (`0x5425a8`).
        assert!([TYPE_PLAYER, 5, 7].into_iter().all(|t| !is_competitor(t)));
    }

    #[test]
    fn structures_have_the_size_of_the_game() {
        assert_eq!((mem::size_of::<Business>(), mem::size_of::<Event>()), (0x14, 0x18));
        assert_eq!((mem::offset_of!(Business, next), mem::offset_of!(Business, jobs)), (0x08, 0x0c));
        assert_eq!(mem::offset_of!(EventQueue, current), 0x08);
    }

    #[test]
    fn patched_jumps_reach_their_targets() {
        let target = |offset: usize| SHIP_COUNT + offset as u32 + 2 + u32::from(SHIP_COUNT_PATCHED[offset + 1]);
        assert_eq!((SHIP_COUNT_PATCHED[5], target(5)), (0x74, 0x4de85c));
        assert_eq!((SHIP_COUNT_PATCHED[10], target(10)), (0x75, 0x4de853));

        let patch = choose_buyer_patch(0x1000_0000);
        assert_eq!((patch[5], CHOOSE_BUYER + 7 + u32::from(patch[6])), (0xeb, CHOOSE_BUYER_END));
    }
}
