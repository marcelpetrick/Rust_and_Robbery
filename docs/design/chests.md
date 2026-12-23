# Treasure chests

Purpose: describe how treasure chests open, what they hold, how they sound and how they are saved.
Owner wish: WISH-019 (chests that can be opened) and WISH-020 (better looking pickups), 2026-12-10, see
[owner wishes](../decisions/0002-owner-wishes.md).
Rules: `rr_core::chest`. Chest data: `rr_core::campaign::chests`. Game side: `rr_game::chests` and the
pickup look in `rr_game::models::pickups`.

## 1. What the player does

1. Look at a chest within reach. The prompt says `F: Open Benedikt's chest (hold: quietly)`.
2. Choose how to open it:
   - **Tap F** (let go within 0.25 s): the lid flies up in 0.8 s with a loud creak. Guards can hear it.
   - **Hold F** for 0.25 s or longer: the lid eases up over 2 s. Nobody hears it. Once the lid moves slowly, letting
     go of F does not change anything.
3. When the lid is up, the game shows what the player notices inside (a note, a list of debts, a monogram).
4. Take the contents:
   - The first F on the open chest takes the top item: `F: Take the bread`.
   - The next F takes everything that is left: `F: Take all (1)`.
   - Looking straight at one item inside and pressing F takes just that item.
5. An empty chest says: "Someone got here first. Possibly you."

A locked chest says `F: Open Fuchs's Strongbox (locked)`. Without its key, F rattles the padlock and the player hears
"Locked. Somewhere in this house a key is feeling very smug." With the key (picked up anywhere in the level), F turns the
key, the padlock comes off and the lid starts to move. There is no lockpicking yet.

You can see that a step worked: the prompt changes, the lid moves, and the notice line at the bottom names what was taken.

## 2. States

```mermaid
stateDiagram-v2
    direction LR
    [*] --> Locked: level data has a key
    [*] --> Closed: no key
    Locked --> Locked: F without key (rattle)
    Locked --> Deciding: F with key (unlock)
    Closed --> Deciding: F pressed
    Deciding --> Slow: F still held after 0.25 s
    Deciding --> Fast: F let go before 0.25 s (creak noise)
    Slow --> Open: 2 s after the press
    Fast --> Open: 0.8 s swing
    Open --> Open: F takes the top item, then all

    classDef shut fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef moving fill:#8A7346,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    classDef loud fill:#A0442F,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    classDef quiet fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef done fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class Locked,Closed shut
    class Deciding moving
    class Fast loud
    class Slow quiet
    class Open done
```

View: state diagram of one chest (`rr_core::chest::ChestState`). "Deciding", "Slow" and "Fast" are the three cases of
`ChestState::Opening`: `style: None`, `Some(OpenStyle::Slow)` and `Some(OpenStyle::Fast)`.

## 3. Numbers

| Rule | Value | Where |
|---|---|---|
| Hold time that chooses the quiet way | 0.25 s | `chest::HOLD_SECS` |
| Fast swing | 0.8 s | `chest::FAST_OPEN_SECS` |
| Slow swing | 2.0 s | `chest::SLOW_OPEN_SECS` |
| Creak of an ordinary lid, player standing | 1.0 | `chest::CREAK_LOUDNESS` |
| Creak when crouched | half | `chest::creak_loudness` (uses `Stance::loudness_factor`) |
| Slow lid | no noise at all | `Chest::tick` returns `Eased`, never a `NoiseEvent` |
| Lid opening angle | 1.75 rad (100 degrees), smooth start and stop | `chests::LID_OPEN_ANGLE`, `chests::ease` |
| Quilt top, where the contents rest | 0.12 m below the wall tops | `furniture::CHEST_QUILT_GAP` |
| Contents layout | centred front to back, spread over 70 % of the width, up to 1.4 times their size on the ground; smaller when a thing would come within 0.01 m of the shut lid or fill more than 95 % of its slot; a thing that can be larger lying down (a goblet) lies on its side | `chests::CONTENT_SPREAD`, `chests::CONTENT_SCALE`, `chests::content_pose` |
| Space behind a chest | enough for the open lid: each chest stands 0.3 to 0.45 m from its wall | `chests::tests::open_lids_stay_out_of_the_walls` |

The creak is a `NoiseEvent` of kind `NoiseKind::ChestLid`. Guards hear it through the normal rule: perceived loudness is
`loudness * 16 / (16 + d²)` (d in metres from the chest to the guard's ears), heard at 0.12 or more, and a wall
between them multiplies it by 0.35. So a standing thief who taps open an ordinary chest is heard up to about 10.8 m
away in the open, a crouching one up to about 7.1 m. The heavy study strongbox (1.3) carries to about 12.5 m, the toll chest (1.1) to about 11.4 m and the soft linen chest
(0.8) to about 9.5 m.

## 4. Chests per level

| Level | Chest | Where | Lock | Contents |
|---|---|---|---|---|
| Tutorial yard | Benedikt's chest | Inside the shed | none | Benedikt's emergency bread, Benedikt's Rainy-Day Coins (8) |
| Mansion | Fuchs's Strongbox | Upstairs study | Strongbox Key, on the bed in the bedroom | Signet Ring of Albrecht Fuchs (75), Purse of Gold Crowns (60) |
| Mansion | Linen Chest | Upstairs maids' room | none | Embroidered Nightcap (15), Lavender Sachets (5) |
| Warehouse | Toll Chest | Guild office, in the old strongbox corner | none | Harbour Tolls (45), Captain's Gold Tooth (20) |

Chest loot counts towards the mission's loot total like any other loot. The Box of Bribes that used to sit on the
warehouse strongbox now lies on the office desk, because the strongbox became the toll chest and its lid opens.

## 5. Saving

Save format version 3 stores every chest of the level in `WorldState::chests`, sorted by id: state, contents, creak
and whether something was taken since the lid opened. Version 2 files load with an empty list, which means "every
chest as the level made it". A lid that was moving when the game was saved keeps moving after loading. A lid that was
still deciding (F held for less than 0.25 s) is shut after loading and makes no noise: press F again to open it.

## 6. Pickup look (WISH-020)

- Every pickup is a modelled prop (goblet, spoon, purse, jar, bread, apple, cheese, bow, quiver, coins).
- The pickup in focus gets a soft glint above it. Its size and its light breathe slowly together. It never spins.
- Loot is labelled with its value: `F: Take Benedikt's lucky spoon - 5 crowns`. Keys and letters (worth 0) show no value.
- Loot worth 40 crowns or more twinkles now and then, but only where a light reaches it (light level 0.3 or more at
  the item). In the dark it stays dark, so the twinkle never gives away a dark corner and never hides a lit one.

## 7. Assumptions

- "Take all on second F": the first F on an open chest takes the top item, the second takes the rest. Taking one item
  by looking at it also counts as the first take.
- After the hold threshold the slow opening is committed. Letting go does not stop the lid half way.
- Items that do not fit (a full food stack) stay in the chest and the player hears why.
- The prompt uses "-" instead of a long dash, because the bundled interface font has printable ASCII only.
- Opening a chest is optional. The tutorial does not need it; the autoplay run eases Benedikt's chest open once and
  empties it.

## 8. Acceptance checks

| Check | Test |
|---|---|
| Tap opens fast and loud; Gerald hears it | `rr_game` `chests::tests::a_tap_yanks_the_lid_and_gerald_hears_it`; rules: `rr_core` `chest::tests::a_tap_opens_fast_and_loud`, `a_crouched_tap_is_half_as_loud` |
| Hold opens slowly and silently; Gerald stays calm | `chests::tests::holding_the_key_opens_the_lid_in_silence`; `chest::tests::holding_opens_slowly_and_silently` |
| Locked without and with key | `chests::tests::a_locked_chest_rattles_until_its_key_is_found`; `chest::tests::a_locked_chest_needs_its_key` |
| Taking items into the inventory | `chests::tests::the_top_item_comes_first_then_all_the_rest`, `looking_at_one_thing_in_the_chest_takes_just_that`, `bread_that_does_not_fit_stays_in_the_chest` |
| Save and load | `chests::tests::chests_survive_quicksave_quickload_and_restart`, `a_lid_saved_while_the_key_was_down_loads_shut_and_silent`, `a_lid_already_on_its_way_goes_on_after_a_load`; `rr_core` `save::tests::chests_round_trip_in_the_world`, `version_2_files_get_an_empty_chest_list` |
| Level data | `rr_core` `campaign::chests::tests`; `chests::tests::mission_levels_bring_their_own_chests` |
| Autoplay opens the yard chest | `tests/autoplay_tutorial.rs` |
| Contents show from a standing view (raised on the quilt, centred, larger) | `chests::tests::the_contents_lie_large_and_centred_on_the_quilt`, `every_content_fits_under_the_closed_lid`, `the_grab_sphere_of_a_thing_in_a_chest_holds_all_of_it`; `models::furniture::tests::a_quilt_raises_the_contents_close_to_the_rim`; screenshots in section 9 |
| Glint and twinkle | `models::pickups::tests::glints_breathe_and_valuables_twinkle_now_and_then`, `valuables_twinkle_only_in_the_light` |

## 9. Screenshots

Run these from the repository root on a machine with a GPU. Each command is done when the PNG file exists.

```sh
# Benedikt's chest, closed, seen from the middle of the shed.
cargo run --release -- --spawn -16.4,0,-12.8,0,-35 --screenshot docs/screenshots/chest-closed.png
# The same chest open, seen while standing, with the bread and the coins on the quilt.
cargo run --release -- --open-chests --spawn -16.4,0,-13.0,0,-28 --screenshot docs/screenshots/chest-open.png
# Fuchs's strongbox in the study, open, with the ring (goblet model) and the purse.
cargo run --release -- --mission mansion --open-chests --spawn 10.2,3.5,-5.5,0,-28 --screenshot docs/screenshots/chest-strongbox.png
```
