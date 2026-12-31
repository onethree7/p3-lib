# p3-lib-plus

Mods, bug fixes and tools for **Patrician III 1.1**.

This is a continuation of [P3Modding/p3-lib](https://github.com/P3Modding/p3-lib) by Benedikt Radtke (Trolldemorted). It has all the mods from there and adds new ones. The goal is still to get this work into the original project, and the pull requests are linked below. Until they are merged, new versions come out here.

**[Download the latest release](https://github.com/onethree7/p3-lib/releases/latest)**

## Install

No build required. Close the game.

1. **First install only** – Put [Patrician3_modloader.exe](https://p3modding.github.io/modloader/Patrician3_modloader.exe) and `p3_modloader.dll` from the release next to `Patrician3.exe`.
2. From `mods.zip`, extract the mods you want into the game's `mods` folder. Create it if needed.
3. Run `Patrician3_modloader.exe`.

To uninstall a mod, remove its DLL. The mods change memory only, not the executable or the format of the savegames. Keep a backup of your savegames anyway.

**Founding towns?** Take `fix_settlement_fishery_crash`, `fix_event_queue_overflow` and `fix_new_settlement_ware_production`. The first two prevent a crash and a game that quietly stops working, and both problems get stored in your savegame.

## New here

### Bug fixes

| Mod | What it does | Upstream |
|---|---|---|
| [fix_event_queue_overflow](mod-fix-event-queue-overflow) | With eight founded towns, loans, the merchants' routines and the growth of the competitors no longer stop for good | [#25](https://github.com/P3Modding/p3-lib/pull/25) |
| [fix_settlement_fishery_crash](mod-fix-settlement-fishery-crash) | No more crash in games with founded towns, also repairs affected savegames | [#24](https://github.com/P3Modding/p3-lib/pull/24) |
| [fix_patrol_mission_crash](mod-fix-patrol-mission-crash) | No more crash in the mailbox after accepting a patrol in the English version | [#20](https://github.com/P3Modding/p3-lib/pull/20) |
| [fix_pirate_right_click](mod-fix-pirate-right-click) | Right-clicking a pirate on the sea map attacks him instead of setting a waypoint | [#22](https://github.com/P3Modding/p3-lib/pull/22) |

### Gameplay and comfort

| Mod | What it does | Upstream |
|---|---|---|
| [competitor_expansion](mod-competitor-expansion) | Your own fleet no longer cripples your competitors: they keep ordering ships and founding offices. Makes the game harder | |
| [remember_selected_ship](mod-remember-selected-ship) | Shipyard, tavern and weaponsmith open with the ship you selected | [#21](https://github.com/P3Modding/p3-lib/pull/21) |
| [tavern_captain_availability](mod-tavern-captain-availability) | New captains in the taverns no longer depend on the size of your fleet | |
| [unload_and_return](mod-unload-and-return) | Hold Shift while sending a ship: it unloads into your office and comes back | |

### Fixes to existing mods

- shipyard_details, town_hall_details, debug_navpoint_matrix: no crash if `ddraw_Dll.dll` is relocated or replaced, for example by a [D3D11 renderer](https://github.com/onethree7/patrician-d3d11) ([#19](https://github.com/P3Modding/p3-lib/pull/19))
- town_hall_details: the Details page no longer redraws the whole window every frame ([#23](https://github.com/P3Modding/p3-lib/pull/23))
- shipyard_details: the veil behind the text is always complete

## From the original project

### Bug fixes

| Mod | What it fixes |
|---|---|
| [fix_bath_house_bribe_blunders](https://p3modding.github.io/bugs/bath-house-bribes-blunders.html) | Failed bribes credited to another merchant, and the limit for bribed councillors that did not work |
| [fix_damage_to_offside_ship_artillery](https://p3modding.github.io/bugs/damage-to-offside-ship-artillery.html) | Hits that damage the guns on the wrong side of the ship |
| [fix_invulnerable_ship_artillery_slots](https://p3modding.github.io/bugs/invulnerable-ship-artillery-slots.html) | Guns in the first two slots that cannot be destroyed from the left |
| [fix_market_hall_production_town](https://p3modding.github.io/bugs/market-hall-production-town.html) | Daily numbers shown as weekly production of the town in the market hall |
| [fix_multiplayer_locks](https://p3modding.github.io/bugs/multiplayer-locks.html) | Lost operations that put multiplayer games out of sync |
| [fix_new_settlement_ware_production](https://p3modding.github.io/bugs/new-settlement-ware-production.html) | Founded towns that produce the wrong goods |
| [fix_siege_beggar_satisfaction_bonus](https://p3modding.github.io/bugs/siege-beggar-satisfaction-bonus.html) | Beggars who get more satisfied with every siege the town repels |
| [fix_uncompressed_trade_route_loading](https://p3modding.github.io/bugs/uncompressed-trade-route-loading.html) | Uncompressed trade routes that do not load |

### Gameplay and comfort

| Mod | What it does |
|---|---|
| [high_res](https://p3modding.github.io/patches/high-res.html) | 1920 x 1080 |
| [increase_alderman_found_settlement_mission_limit](https://p3modding.github.io/patches/increase-alderman-found-settlement-limit.html) | The alderman still offers the mission to found a town when there are 26 or more |
| [scrollmap_render_all_ships](https://p3modding.github.io/patches/scrollmap-render-all-ships.html) | The sea map shows every ship at sea |
| [shipyard_details](https://p3modding.github.io/patches/shipyard-details.html) | Employees, markup and experience of the shipyard |
| [tavern_show_all_sailors](https://p3modding.github.io/patches/tavern-show-all-sailors.html) | The tavern shows all available sailors |
| [town_hall_details](https://p3modding.github.io/patches/town-hall-details.html) | Stock and consumption in the Hanse, and details of the alderman's missions |
| [debug_navpoint_matrix](mod-debug-navpoint-matrix) | For developers: draws the navigation points |

Two more are only available as source: [new_settlement_more_production](mod-new-settlement-more-production) and [trading_office_prices_synchronization](mod-trading-office-prices-synchronization).

## Tools and libraries

- `aimcli` converts the game's `.aim` images to BMP, `cprcli` extracts `.cpr` archives.
- [navpointmatrixcli](navpointmatrixcli) calculates the navigation matrix.
- `p3-api` gives mods access to the data and functions of the game, `p3-modloader` loads them.

How the game works inside is documented in [Patrician 3 Insights](https://p3modding.github.io/).

## Build

Needs Rust on Windows. Everything is built for `i686-pc-windows-msvc`.

```powershell
rustup target add i686-pc-windows-msvc
cargo build --release
```

The DLLs are in `target/i686-pc-windows-msvc/release/`. To test a mod, run `cargo test -p mod-fix-event-queue-overflow`, for example. The tests of `p3-aim` need `cargo test -p p3-aim -- --nocapture`.

## Report a bug

[Open an issue](https://github.com/onethree7/p3-lib/issues) with your game version (GOG or Steam), the list of your mods and, if you can, a savegame from before the problem.

## License

[Apache 2.0](LICENSE), like the original. Thanks to Benedikt Radtke and everyone who contributed to P3Modding.
