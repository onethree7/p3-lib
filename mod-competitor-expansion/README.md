# Competitor Expansion

**Your own fleet cripples your competitors.** The game allows one ship per 400 inhabitants in the whole Hanse, and the developers made the bad choice to count your ships as well. Once your fleet is large enough, no competitor ever orders a ship again, no matter how rich he is. The better you play, the weaker your opponents get.

An example from a savegame of 1413: 233,986 inhabitants allow 584 ships. The player owns 451, the town traders 103 and all twelve competitors together 61. That is 615, so the competitors are stuck with about five ships each, with millions in the bank.

On top of that, no competitor may own more than six trading offices. With this mod, your ships no longer count and the office limit is gone.

| | Original 1.1 | With the mod |
|---|---|---|
| Offices per competitor | 6 at most | no limit, one in every town is possible |
| Choice of the town | may pick a town where he already has an office, then nothing happens | only towns where he has no office yet |
| Ships allowed in the whole Hanse | population / 400, **including the player's ships** | population / 400, without the player's ships |
| Shipyard for a new ship | the first with the materials, **no matter how many ships are waiting there** | the first free one with the materials. At an occupied yard, at most one competitor waits |

The mod changes memory only. It does not touch the executable or the format of the savegames.

## Installation

Close the game, place `competitor_expansion.dll` in the modloader's `mods` folder and start the game through the modloader. Remove the DLL to uninstall the mod.

It works with existing savegames. The two events have already been scheduled there, so it can take up to 36 days for ships and up to 52 days for offices until something happens for the first time.

Without the mod, a savegame still loads. Offices and ships stay, and the original limits apply to everything that would come next.

In multiplayer, every player would need the mod, because every computer calculates the events itself. This has not been tested.

## How the original works

All addresses are those of the 1.1 executable. A merchant's type is at `+0x08`: 0 is the player, 1 a competitor, and town traders have bit 4 set.

Two entries of the event queue (`0x6dd73c`) drive the growth of the competitors. There is only one of each for all competitors together. The event loop at `0x4d85c0` calls the function, which then moves the due time of its own event. One day has 256 ticks.

### Offices: `0x4de4f0`, event type `0x2a`

1. **Merchant.** Competitors with six or more offices are skipped (`0x4de56d`: `cmp esi, 6; jae`). Of the others, the one with the most gold per office is chosen. It has to be more than 40,000.
2. **Town.** The market has to be open. A town is ruled out if less than about 70 % of the jobs in the businesses of all other merchants are taken; the player's businesses do not count. The rest is rated:

   `1000 * facilities with an output above 1000 / number of offices in the town`

3. **Office.** `0x5308a0` creates the office. The competitor pays nothing for it.
4. **Waiting time.** `(merchant index + town index + 120) * 72` ticks, or 21 days if there was no candidate.

As soon as all competitors have six offices, step 1 finds nobody and the event only reschedules itself.

```text
4de554  xor  ecx, ecx                   ; walk through the offices of the competitor
4de556  inc  esi
4de557  mov  cx, [eax+0x2c8]            ; his next office
        ...
4de56b  jne  4de554
4de56d  cmp  esi, 6                     ; six offices:
4de570  jae  4de58a                     ; next merchant
        ...
4de5a3  cmp  eax, edx                   ; nobody left?
4de5a5  jb   4de5c3
4de5b9  add  dword [eax], 0x1500        ; try again in 21 days
```

#### Why raising the limit is not enough

Step 2 does not ask whether the chosen merchant already has an office in the best town. If he does, `0x5308a0` returns the existing office and nothing changes. The next event sees the same situation and makes the same choice, so the expansion is stuck for good.

```text
4de6f0  cmp  [esp+0x20], eax            ; best rating so far
4de6f4  jae  4de702
4de6fa  mov  [esp+0x20], eax            ; only the rating decides, his offices are not looked at
4de6fe  mov  [esp+0x1c], edx            ; best town
        ...
4de737  push 1                          ; create if there is none
4de739  push edi                        ; town
4de73a  push eax                        ; merchant
4de740  call 5308a0                     ; the result is not checked
```

With six offices as the limit this rarely shows. Without it, it happens almost at once. With only the 6 patched to 127, a savegame from 1413 produced two new offices, and then the third event got stuck.

### Ships: `0x4de790`, event type `0x2b`

1. **Limit.** The ships of all merchants are added up. If `ships * 400 >= population of all towns`, nobody orders a ship and the event returns after 21 days.
2. **Merchant.** The competitor with the fewest ships is chosen.
3. **Ship.** A Holk with 40,000 gold or more, unless his home town lies on a river. Otherwise a Kraier.
4. **Yard.** Starting with his home town, the first town is taken that has a yard and the materials. They come from his office, his ships in the port and the market of the town. The order is command `0x2c`, and he pays the full price.
5. **Waiting time.** 36 days, even if no yard could take the order.

```text
4de7fb  mov  cx, [eax+8]                ; type of the merchant
4de7ff  test cx, cx
4de802  je   4de853                     ; the player
4de804  test cl, 4
4de807  jne  4de853                     ; a town trader
        ...                             ; a competitor: count his ships in EDX
4de855  mov  dx, [eax+0x478]            ; the others: number of ships, player included
4de85c  mov  eax, [esp+0x10]
4de860  add  eax, edx                   ; total
        ...
4de86c  lea  eax, [edx+edx*4]
4de86f  lea  eax, [eax+eax*4]
4de872  shl  eax, 4                     ; total * 400
4de875  cmp  eax, ebx                   ; population of all towns
4de877  jae  4de99d                     ; no order
```

Step 4 never looks at the queue of the yard. A yard builds one ship after the other, so if only one town has all the materials, everybody lines up there. That is often the town the player supplies best. In a savegame of 1414, 15 ships were waiting in Lübeck, seven of them the player's. The last one had to wait three years, while twelve other yards had nothing to do.

```text
4de94d  call 52b2c0                     ; yard and materials? The queue is not checked
4de952  test al, al
4de954  jne  4de983                     ; yes: place the order
4de960  inc  eax                        ; no: next town
        ...
4de974  cmp  eax, ecx                   ; back at the home town?
4de976  jne  4de931
```

The sum in step 1 includes the fleet of the player. 450 ships of his own alone use up the share of 180,000 inhabitants. The larger his fleet grows, the longer the competitors stand still.

## What the mod changes

| Address | Original | Patch |
|---|---|---|
| `0x4d8913` | `call 0x4de4f0` | calls the mod's office event, which replaces the original |
| `0x4de92d` | loop that looks for a yard | calls the mod's search, which prefers free yards |
| `0x4de7ff` | 14 bytes, see below | same length, the player's ships count as 0 |

**Office event.** The rules for merchant, town and rating are the original ones with these differences:

- There is no limit for the number of offices.
- Towns where the merchant already has an office are left out. If no town remains for him, it is the turn of the next competitor.
- Gold is compared as a signed number. The original takes a competitor in debt for the richest of all.

**Shipyard.** The search still starts in the home town and goes through the towns once.

1. The first free yard with the materials gets the order. If no free yard can build the planned ship, the next smaller type is tried, down to a Kraier.
2. If no yard is free, the ship has to wait at the occupied yard whose queue ends first. Yards where a competitor's ship is already being built or waiting are left out, so they cannot jam one.
3. If that fails as well, the event tries again after 3 days instead of 36.

**Ship event.** The rest of the original function runs unchanged except for the sum of the ships. Three instructions are arranged differently to make room for one more jump target:

```text
original                                patched
4de7ff  66 85 c9  test cx, cx           4de7ff  33 d2     xor  edx, edx
4de802  74 4f     je   4de853 (player)  4de801  66 85 c9  test cx, cx
4de804  f6 c1 04  test cl, 4            4de804  74 56     je   4de85c (player)
4de807  75 4a     jne  4de853 (trader)  4de806  f6 c1 04  test cl, 4
4de809  33 c9     xor  ecx, ecx         4de809  75 48     jne  4de853 (trader)
4de80b  33 d2     xor  edx, edx         4de80b  33 c9     xor  ecx, ecx
```

`4de853` loads the merchant's ship count into EDX, `4de85c` adds EDX to the sum.

The mod compares the original bytes at all patch sites first. With another version, or if something else has already changed them, it does nothing.

## What stays as it is

These are rules that react to the state of the world, not fixed ceilings:

- 40,000 gold per office as the minimum for another office.
- Towns with too few workers get no new offices until the jobs are filled.
- One ship per 400 inhabitants, for competitors and town traders.
- Ships need materials, and all five of them have to be available in the same town.
- Bids at ship auctions still depend on a "desired capacity" of 240 loads per competitor.
- New businesses. The event for them (`0x4deba0`) has no limit per competitor, but only builds in towns where he has an office. More offices therefore mean more businesses.

## What to expect in the game

- The pace is that of the original: an office every 40 to 52 days and a ship every 36 days, for all competitors together.
- Competitors compete with the player for workers, building ground, goods and customers in many more towns, including those he has founded.
- They buy timber, cloth, iron goods, hemp and pitch for their ships from the markets of the yard towns and occupy the yards there.
- Offices are still free of charge for the competitors.

## Tests

`cargo test` covers the decisions in `src/rules.rs`, the layout of the structures and the jump targets of the patch.

The release DLL was also run in an x86 emulator together with the code and the complete memory of a running game. The savegame is from 1413, with 32 towns, 12 competitors with 6 offices each, and 450 ships of the player:

- The original founds nothing and orders nothing.
- With the mod, the first two offices are those the original would choose without its limit.
- 280 offices were founded one after the other. None is a duplicate, and all lists in the game's memory were intact.
- Ship orders were carried out by the game's own yard code, up to the point where the markets, which stand still in the emulator, had run out of materials.
- With full markets, every free yard got exactly one ship, then every yard with only the player's ships one more, and then nobody ordered. 400 random situations of yards, markets and merchants matched the rules above.
- The population limit still applies to the ships of the others, exact to one inhabitant.

It has not been played for years yet.

## Eight or more founded towns

The original has another bug that can stop the whole event queue, and then neither event is called any more, with or without this mod. See [mod-fix-event-queue-overflow](../mod-fix-event-queue-overflow/README.md). Use both mods if you found towns.

## Build

```powershell
cargo test --target=i686-pc-windows-msvc -p mod-competitor-expansion
cargo build --release -p mod-competitor-expansion
```

The DLL is in `target/i686-pc-windows-msvc/release/`.
