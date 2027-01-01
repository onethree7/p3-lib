use hooklet::windows::x86::{get_rel32_from_absolute, replace_slice_rwx, HookError};
use log::{debug, error};
use p3_api::{
    data::p3_ptr::P3Pointer,
    game_world::{GAME_WORLD_ADDRESS, GAME_WORLD_PTR},
    ships::ShipsPtr,
};
use std::{iter, mem, slice};

use crate::rules::{next_office, next_yard, Competitor, Town, EFFECTIVE_OUTPUT};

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

/// Start of the loop in the ship event that looks for a shipyard. The order lies at `[esp+0x18]` and
/// contains the home town of the merchant at this point.
///
/// ```text
///          original                        patched
/// 4de92d   mov eax, [esp+0x24]             lea  eax, [esp+0x18]
/// 4de931   mov ecx, [esp+0x1c]             push eax
/// 4de935   push edi                        call find_yard
/// 4de936   push ecx                        test al, al
/// 4de937   lea ecx, [eax+eax*4]            jne  4de983  (place the order)
/// 4de93a   lea edx, [esp+0x3c]             jmp  4de978  (return)
/// ...      next town until one can build   (not reached)
/// ```
const YARD_LOOP: u32 = 0x4de92d;
const YARD_LOOP_ORIGINAL: &[u8; 17] = b"\x8b\x44\x24\x24\x8b\x4c\x24\x1c\x57\x51\x8d\x0c\x80\x8d\x54\x24\x3c";
const PLACE_ORDER: u32 = 0x4de983;
const NO_ORDER: u32 = 0x4de978;

/// `can_build(details, ship_type, merchant)` of a town: is there a yard for this type, and are all
/// materials available? Writes materials, price and building time to `details`.
const CAN_BUILD: u32 = 0x52b2c0;
/// `queue_end(ship)` of a town: when is this ship finished, or with -1, the last one in the queue?
const QUEUE_END: u32 = 0x52afc0;

const EVENT_QUEUE: *const EventQueue = 0x6dd73c as *const EventQueue;
/// The ship event has already moved its due time by 36 days when it looks for a yard.
const SHIP_DELAY: u32 = 0x2400;
/// Until the next attempt if nobody can build, 3 days.
const SHIP_RETRY: u32 = 0x300;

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
const SHIP_OWNER: u32 = 0x00;
const SHIP_NEXT_IN_YARD: u32 = 0x06;
const TYPE_PLAYER: u16 = 0;
const TYPE_TOWN_TRADER: u16 = 4;
const OFFICE_TOWN: u32 = 0x2c6;
const OFFICE_FIRST_BUSINESS: u32 = 0x2cc;
const TOWN_FLAGS: u32 = 0x76c;
const TOWN_MARKET_OPEN: u32 = 0x100;
/// First ship of the building queue. Repairs have a list of their own at `+0x81e`.
const TOWN_FIRST_SHIP_IN_YARD: u32 = 0x81c;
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

/// Command `0x2c`, as the ship event prepares it on its stack.
#[repr(C)]
struct ShipOrder {
    _command: u32,
    ship_type: u32,
    merchant: u32,
    town: u32,
    _unknown_10: u32,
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

/// Is a competitor's ship being built or waiting in the yard?
unsafe fn competitor_in_yard(ships: &ShipsPtr, first: u16) -> bool {
    let merchants: u16 = GAME_WORLD_PTR.get(WORLD_MERCHANT_COUNT);
    iter::successors(ships.get_ship(first), |ship| ships.get_ship(ship.get(SHIP_NEXT_IN_YARD)))
        .take(ships.get_ships_size().into())
        .map(|ship| ship.get::<u8>(SHIP_OWNER).into())
        .any(|owner| owner < merchants && is_competitor(merchant_type(owner)))
}

/// Replaces the search for a shipyard in the ship event. Returns false if nobody can build now.
unsafe extern "stdcall" fn find_yard(order: *mut ShipOrder) -> bool {
    let order = &mut *order;
    let can_build: unsafe extern "thiscall" fn(u32, *mut [u32; 24], u32, u32) -> bool = mem::transmute(CAN_BUILD);
    let queue_end: unsafe extern "thiscall" fn(u32, u32) -> u32 = mem::transmute(QUEUE_END);
    let ships = ShipsPtr::new();

    let yard = next_yard(order.town, GAME_WORLD_PTR.get_towns_count().into(), order.ship_type, |town, ship_type| {
        let town = GAME_WORLD_PTR.get_town(town as u8);
        if !can_build(town.address, &mut [0; 24], ship_type, order.merchant) {
            return None;
        }
        let first = town.get(TOWN_FIRST_SHIP_IN_YARD);
        if ships.get_ship(first).is_none() {
            return Some(0);
        }
        // One competitor per yard, or the queue grows faster than the yard can build.
        (!competitor_in_yard(&ships, first)).then(|| queue_end(town.address, u32::MAX).max(1))
    });
    let Some((town, ship_type)) = yard else {
        debug!("No yard for merchant {}", order.merchant);
        *due_time(EVENT_QUEUE) -= SHIP_DELAY - SHIP_RETRY;
        return false;
    };
    debug!("Merchant {} orders a ship of type {ship_type} in town {town}", order.merchant);
    (order.town, order.ship_type) = (town, ship_type);
    true
}

unsafe fn matches(address: u32, expected: &[u8]) -> bool {
    slice::from_raw_parts(address as *const u8, expected.len()) == expected
}

fn call(address: u32, target: u32) -> [u8; 5] {
    let [a, b, c, d] = get_rel32_from_absolute(address, target);
    [0xe8, a, b, c, d]
}

fn yard_loop_patch(target: u32) -> [u8; 16] {
    let jump = |from: u32, to: u32| (to - from) as u8;
    let mut patch = *b"\x8d\x44\x24\x18\x50\xe8\0\0\0\0\x84\xc0\x75\0\xeb\0";
    patch[5..10].copy_from_slice(&call(YARD_LOOP + 5, target));
    patch[13] = jump(YARD_LOOP + 14, PLACE_ORDER);
    patch[15] = jump(YARD_LOOP + 16, NO_ORDER);
    patch
}

unsafe fn install() -> Result<(), HookError> {
    replace_slice_rwx(SHIP_COUNT, SHIP_COUNT_PATCHED)?;
    replace_slice_rwx(YARD_LOOP, &yard_loop_patch(find_yard as *const () as u32))?;
    replace_slice_rwx(OFFICE_EVENT_CALL, &call(OFFICE_EVENT_CALL, office_event as *const () as u32))?;
    Ok(())
}

#[no_mangle]
pub unsafe extern "C" fn start() -> u32 {
    p3_api::mods::init_mod();

    if !matches(OFFICE_EVENT_CALL, &call(OFFICE_EVENT_CALL, OFFICE_EVENT))
        || !matches(OFFICE_LIMIT, OFFICE_LIMIT_ORIGINAL)
        || !matches(YARD_LOOP, YARD_LOOP_ORIGINAL)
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
        assert_eq!((mem::offset_of!(ShipOrder, ship_type), mem::offset_of!(ShipOrder, town)), (0x04, 0x0c));
    }

    #[test]
    fn patched_jumps_reach_their_targets() {
        let target = |offset: usize| SHIP_COUNT + offset as u32 + 2 + u32::from(SHIP_COUNT_PATCHED[offset + 1]);
        assert_eq!((SHIP_COUNT_PATCHED[5], target(5)), (0x74, 0x4de85c));
        assert_eq!((SHIP_COUNT_PATCHED[10], target(10)), (0x75, 0x4de853));

        let patch = yard_loop_patch(0x1000_0000);
        assert_eq!((patch[12], YARD_LOOP + 14 + u32::from(patch[13])), (0x75, PLACE_ORDER));
        assert_eq!((patch[14], YARD_LOOP + 16 + u32::from(patch[15])), (0xeb, NO_ORDER));
        let distance = i32::from_le_bytes(patch[6..10].try_into().unwrap());
        assert_eq!((YARD_LOOP + 10).wrapping_add_signed(distance), 0x1000_0000);
    }
}
