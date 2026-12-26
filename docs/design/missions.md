# Mission design: the first two real jobs

This document describes the two missions that follow the tutorial. It covers the story, the objectives, the level layouts and the routes through each level.

- Requirements: WISH-005 (two real missions after the tutorial), MSN-001 to MSN-005 (mansion), PRD-003 (fixed mission order) and PRD-007 (no reward for kills or knockouts). See `docs/vision.md` sections 3, 4, 12 and 22.15 and `docs/decisions/0002-owner-wishes.md`.
- Implementation: `crates/rr_core/src/campaign/`. The text and the numbers in this document are copied from that code. If they differ, the code is right and this document is out of date.
- Acceptance checks: `cargo test -p rr_core campaign`. The tests check the mission order, the objectives, the briefing lengths, every layout point and every route listed here.

## 1. Campaign order

The campaign order is the tutorial, the mansion, the warehouse. With free choice of jobs (WISH-036, on by default since 2026-12-12) every mission can be started from the job board. With it off, a mission unlocks when the one before it is completed, and the tutorial is always unlocked. See [the menu design](menu.md#3-mission-list).

Purpose of the diagram: show the order and what unlocks each mission. Edges are labelled with the condition.

```mermaid
flowchart LR
    tut[Tutorial<br/>Old Benedikt's Practice Yard]
    man[Mission 1<br/>The Merchant's Mansion]
    war[Mission 2<br/>The Guild Warehouse]
    done([Campaign so far complete])
    tut -->|spoon taken, gate left unseen| man
    man -->|reliquary delivered| war
    war -->|seal delivered| done
    classDef mission fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef finish fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    class tut,man,war mission
    class done finish
    linkStyle default stroke:#77736B,stroke-width:2px
```

| Stable id | Title | Contact | Loot target (crowns) |
|---|---|---|---|
| `tutorial` | Old Benedikt's Practice Yard | Old Benedikt | 5 (the lucky spoon) |
| `mansion` | The Merchant's Mansion | Mother Wrenna | 300 |
| `warehouse` | The Guild Warehouse | Mother Wrenna | 250 |

### Rules shared by both missions

- **Success:** every required objective is done and the loot target is met.
- **Partial success:** every required objective is done, but the loot target is missed. The mission still counts as completed and the next one unlocks. The contact grumbles.
- **Reward:** loot value, plus 50 crowns for each optional objective done, plus 100 crowns for meeting every required objective (`mission_reward`). Kills, knockouts and alarms change nothing (PRD-007).
- **Replays:** a completed mission may be played again. It pays nothing the second time, so money cannot be farmed.
- **Profile:** progress is saved as JSON with a version number. A file with another version, unknown mission ids, or missions out of order is refused with a clear error. The optional `best` list keeps the most loot and the fastest time of each completed mission for the main menu; see [the menu design](menu.md#3-mission-list).

### Mother Wrenna

Mother Wrenna is a fence. She buys stolen goods from a back room behind a turnip stall in the market. She calls everyone "dear", owns a lot of cats and judges hats harshly. She is never surprised and always slightly disappointed. Old Benedikt sends the player to her after the tutorial.

## 2. Coordinates and level data

All positions are in metres. `x` points east, `y` points up and `z` points south, so north is `-z`. Every box sits on a 0.5 m grid. Feet positions sit on cell centres (`.25` or `.75`).

Each level is a `Layout` value: boxes (`Piece`) with a kind, links, lights, people, animals, items, a spawn point, an extraction zone and the documented routes.

| Piece kind | Meaning |
|---|---|
| `Floor(surface)` | A slab. People walk on its top face. The surface sets the footstep sound. |
| `Wall` | Solid and too high to mantle. |
| `Solid` | Furniture, crates and other props. |
| `Door(Open)` | An unlocked door. |
| `Door(Key(id))` | A locked door. The key item `id` opens it. |
| `Door(Link)` | A barred, latched or guarded door. It is crossed only through the link with its id. Some open from one side only. |
| `Window` | Crossed only through its link. |
| `Stair` | Climbed through its link. It cuts a hole in the floor at its top. |
| `Hatch` | A coal chute or skylight. It cuts a hole in the floor at its top. |
| `Tree` | A trunk with climbable branches. |
| `Climbable` | Ivy, a drainpipe or a ladder. |

The tests turn each layout into a walking grid (`campaign::nav`). A cell is walkable when a floor lies under it and nothing solid fills the space from 0.4 m to 1.7 m above it. Cells connect north, south, east and west. Links connect two feet positions. A route may use only its own links and the keys it can actually pick up on the way.

`check_layout` reports a defect when:

- two things share an id;
- a point lies outside the level bounds;
- a feet position (spawn, patrol point, animal, link end) is not on free floor;
- an item lies inside a solid box;
- a link uses a piece that does not exist or cannot be linked, or ends more than 3 m from it;
- a door does not lead from one floor piece to another;
- a locked door has no key item, or a linked door has no link;
- there is not exactly one target item;
- an item, the extraction zone, or a patrol leg cannot be reached;
- the extraction zone cannot be reached from the target.

## 3. Mission 1: The Merchant's Mansion

### Premise

Albrecht Fuchs is a cloth merchant. He owns half the docks and all of his own opinions. He keeps a Silver Reliquary Box in the study on the upper floor of his house on Linden Row. Mother Wrenna has a client for it. The box holds a saint's toe, allegedly. Nobody has checked which saint.

The player starts in the street at night, outside the perimeter wall.

### Objectives

| Id | Objective | Kind |
|---|---|---|
| `silver_reliquary` | Steal the Silver Reliquary Box from the upstairs study. | Required |
| `escape` | Get back to Mother Wrenna's turnip cart. | Required |
| `love_letters` | Find the Embarrassing Love Letters hidden in the library. | Optional |
| `no_alarm` | Leave without anyone raising the alarm. | Optional |

Loot target: 300 crowns.

### Briefing (Mother Wrenna, 192 words)

The game shows the player's own key where this text says "the forward key" (WISH-037).

> Sit down, dear, and stop dripping on my rug. The job: steal the Silver Reliquary Box from the upstairs study of Albrecht Fuchs, cloth merchant, in his mansion on Linden Row. Bring three hundred crowns of anything not nailed down as well, so my evening is worth it. Do not ask what is inside the box. I did, and the answer was a toe. A saint's toe, allegedly. Two ways into the study: the old walnut tree in the garden leans over the study balcony, so walk into the trunk with the forward key to climb it; or take the study key from the steward's desk. The service gate key lives under a flowerpot, because of course it does. Or slip past Gustav at the front gate; Gustav is distracted by anything, including weather. There is a dog in the yard and a cook in the kitchen, and I am not sure which bites harder. Fuchs also hides love letters in his library. Half the town would pay to read them, and so would I. Then come back to my turnip cart at the west end of the street. Turnips wilt, so be quick.

### Debrief

- **Success:** "The box! And the toe is still in it, how lovely. Fuchs will wake up poorer and, for once, quieter. Your share is counted. Do not spend it on a hat."
- **Partial:** "You brought the box, so the client is happy. You did not bring enough loot, so I am not. Next time fill your pockets. That is what pockets are for."

### Loot

| Id | Item | Value | Where | Position (x, y, z) | Description |
|---|---|---|---|---|---|
| `silver_reliquary` | Silver Reliquary Box (target) | 200 | Study desk | 7.0, 4.3, -3.5 | Contains one saint's toe, allegedly. Do not open it near food. |
| `gilded_inkwell` | Gilded Inkwell | 60 | Study desk | 6.5, 4.3, -3.25 | Gold on the outside, unpaid invoices on the inside. |
| `petty_cash` | Petty Cash Purse | 45 | Study shelf | 10.9, 4.5, -3.0 | Labelled 'For Emergencies'. This is one. |
| `silver_candlesticks` | Silver Candlesticks | 70 | Dining table | -7.5, 0.8, 3.25 | A matched pair. Fuchs counts them every Sunday. Next Sunday will be upsetting. |
| `pearl_earring` | Single Pearl Earring | 90 | Bedroom, on the bed | -8.2, 4.1, -4.5 | Its twin vanished last spring. Frau Fuchs still blames the cat. |
| `saffron_box` | Box of Saffron | 80 | Kitchen table | 7.5, 0.9, 3.75 | Worth more than the cook, as the cook is regularly reminded. |
| `silver_spoons` | Silver Spoons | 35 | Kitchen table | 6.5, 0.9, 4.25 | Six spoons. The seventh is in the soup. |
| `rhenish_wine` | Bottle of Old Rhenish | 40 | Cellar barrels | -0.2, -2.0, 4.2 | Vintage. Possibly vinegar. Either way, expensive. |
| `pewter_tankard` | Pewter Tankard | 15 | Garden bench | -14.0, 0.45, -14.75 | The gardener's. He will assume he drank it. |
| `ham_hock` | The Gardener's Ham Hock (meat for Brutus, 0) | 0 | Garden bench | -14.6, 0.45, -14.75 | Wrapped in a cabbage leaf and labelled 'NOT FOR BRUTUS'. Brutus cannot read. |
| `love_letters` | Embarrassing Love Letters (optional, 0) | 0 | Library shelf | -10.9, 1.6, -3.5 | Tied with a pink ribbon. Every page rhymes 'Albrecht' with 'heartache'. Badly. |
| `service_gate_key` | Service Gate Key | 0 | Under the flowerpot, street | 16.25, 0.0, 22.75 | Found under the flowerpot. It is always under the flowerpot. |
| `study_key` | Study Key | 0 | Steward's desk | 9.0, 0.8, -4.5 | Tagged 'STUDY - DO NOT STEAL'. Helpful. |

Total loot value (target included): 635 crowns.

### Layout

Level bounds: x -26 to 26, y -4 to 12, z -26 to 30. Floors: cellar -3.0 m, ground 0.0 m, upper 3.5 m.

```text
 z=-25 +------------------------------------------------------------+  north wall 3.5 m
       |                         GARDEN (grass)        walnut tree  |
       |   bench, tankard, ham hock                     (6..7,-13)  |
 z=-10 |                                        [balcony 4..11, h3.5]|
 z=-8  |  west  +--------+-------+---------+--------+   SERVICE     |
       |  lawn  |library | hall  | steward | study up|  YARD        |
       |        |bedroom |gallery|  room   |         |               |
 z=0   |        +--------+ stair +---------+--------+   kennel      |
       |        | dining | stair | kitchen | maids up|              |
 z=7.5 |        | guest  |       | hearth  |         |              |
 z=8   |        +--------+-front-+---------+--------+ arch  | yard  |
       |             FRONT COURT (cobble)             wall    |      |
 z=21.5+---ivy-----------[front gate]-----------------[service gate]+  south wall 3.5 m
       |  STREET (cobble)   spawn (-17.75, 26.25)    flowerpot      |
 z=30  +cart (x -26..-23)--------------------------------------------+
      x=-25        -12      -3   3        12       25
```

#### Rooms and floors

| Id | Floor | Surface | x | z | Notes |
|---|---|---|---|---|---|
| `street` | 0.0 | Cobble | -26 to 26 | 22 to 30 | Spawn and the turnip cart. |
| `front_court` | 0.0 | Cobble | -12 to 12 | 8 to 21.5 | Gustav's post. Coal chute at x 6 to 7, z 8.5 to 9.5. |
| `west_lawn` | 0.0 | Grass | -25 to -12 | -8 to 21.5 | Lands under the ivy. |
| `garden` | 0.0 | Grass | -25 to 25 | -25 to -8 | Walnut tree, bench. Henrike patrols here. Duchess roams the west half; Brutus guards the far east corner. |
| `service_yard` | 0.0 | Earth | 12 to 25 | -8 to 21.5 | Kennel (empty: Brutus prefers the garden), Konrad. Yard wall (2.5 m) to the court with an open arch at z 15 to 17. Open to the garden along z -8, east of the house. |
| `cellar` | -3.0 | Stone | -11.5 to 11.5 | -7.5 to 7.5 | Wine racks, barrels. Ottilie fetches wine, once guards can walk stairs (Q66, WISH-086). |
| `library` | 0.0 | Wood | -11.5 to -3.5 | -7.5 to 0 | Shelves on the west wall hide the letters. |
| `dining_room` | 0.0 | Carpet | -11.5 to -3.5 | 0.5 to 7.5 | Table with the candlesticks. |
| `hall` | 0.0 | Stone | -3 to 3 | -7.5 to 7.5 | Double height. Main stair, cellar stair. |
| `stewards_room` | 0.0 | Wood | 3.5 to 11.5 | -7.5 to 0 | Desk with the study key. |
| `kitchen` | 0.0 | Stone | 3.5 to 11.5 | 0.5 to 7.5 | Hearth, table, servants' stair. |
| `bedroom` | 3.5 | Carpet | -11.5 to -3.5 | -7.5 to 0 | Albrecht Fuchs asleep. |
| `guest_room` | 3.5 | Wood | -11.5 to -3.5 | 0.5 to 7.5 | Empty, smells of lavender and regret. |
| `gallery` | 3.5 | Wood | -3 to 3 | -7.5 to -4.5 | Top of the main stair. The rest of the hall is open. |
| `study` | 3.5 | Carpet | 3.5 to 11.5 | -7.5 to 0 | The target. Desk, shelf, window to the balcony. |
| `maids_room` | 3.5 | Wood | 3.5 to 11.5 | 0.5 to 7.5 | Top of the servants' stair. |
| `balcony` | 3.5 | Stone | 4 to 11 | -10 to -8 | Outside the study window. |

Walls: the perimeter wall is 3.5 m high and 0.5 m thick on all four sides. The house shell runs from x -12 to 12 and z -8 to 8, from the cellar to 7 m. Inner walls split the wings from the hall (x -3.5 to -3 and x 3 to 3.5) and north from south (z 0 to 0.5).

#### Doors, windows, stairs and climbing

| Id | Kind | Between | Position | Access |
|---|---|---|---|---|
| `front_gate` | Door | street and front court | x -1.5 to 1.5, z 21.5 to 22 | Link (two-way): opens with F from either side and groans like a door, so Gustav comes to look. |
| `service_gate` | Door | street and service yard | x 17 to 19, z 21.5 to 22 | Key `service_gate_key`. |
| `yard_arch` | Door | service yard and front court | x 12 to 12.5, z 15 to 17 | Open. |
| `front_door` | Door | hall and front court | x -1 to 1, z 7.5 to 8 | Link, one way out: F lifts the bar from inside; from the court the prompt says it is barred from the inside. |
| `kitchen_door` | Door | kitchen and service yard | x 11.5 to 12, z 3 to 4 | Link (two-way): left on the latch for the cat; opens with F from either side, and the latch is heard like a door. |
| `garden_doors` | Door | library and garden | x -8 to -6, z -8 to -7.5 | Link, one way out: F draws the bolts from inside; from the garden the prompt says they are bolted from the inside. |
| `library_door`, `dining_door`, `steward_door`, `kitchen_hall_door`, `pantry_door` | Door | ground-floor rooms | see code | Open. |
| `bedroom_door`, `guest_door` | Door | upper rooms | see code | Open. |
| `study_door` | Door | gallery and study | x 3 to 3.5, z -6.5 to -5.5, upper | Key `study_key`. |
| `linen_door` | Door | maids' room and study | x 9 to 10, z 0 to 0.5, upper | Key `study_key`. |
| `study_window` | Window | balcony and study | x 7 to 8, z -8 to -7.5, sill at 4.3 m | Link (two-way). |
| `ivy` | Climbable | street and west lawn | x -21 to -19, z 22 to 22.5 | Link (two-way) over the wall. |
| `walnut_tree` | Tree | garden and balcony | x 6 to 7, z -13 to -12, 9 m tall | Link (two-way). |
| `coal_chute` | Hatch | front court to cellar | x 6 to 7, z 8.5 to 9.5 | Link, one way down. |
| `cellar_stair` | Stair | cellar and hall | x 1.5 to 3, z -7 to -4 | Link (two-way). |
| `main_stair` | Stair | hall and gallery | x -3 to -1, z -4.5 to 2.5 | Link (two-way). |
| `servants_stair` | Stair | kitchen and maids' room | x 3.5 to 5.5, z 1.5 to 5.5 | Link (two-way). |

#### Lights

| Id | Kind | Position (x, y, z) | Radius | Where |
|---|---|---|---|---|
| 1 | Torch | -2.25, 2.5, 21.25 | 7.0 | Front gate, west |
| 2 | Torch | 2.25, 2.5, 21.25 | 7.0 | Front gate, east |
| 3 | Torch | 2.0, 2.4, 8.25 | 7.0 | Front door |
| 4 | Torch | 12.25, 2.4, 5.0 | 7.0 | Kitchen door |
| 5 | Brazier | 9.0, 1.0, 6.4 | 6.0 | Kitchen hearth, banked low. The light stands at the mouth of the hearth, because a light inside the solid hearth would light nothing for the guards; the fire you see burns 0.6 m further in. |
| 6 | Torch | 0.0, 2.4, -7.25 | 7.0 | Hall, north wall |
| 7 | Candle | 7.5, 4.4, -3.25 | 3.5 | Study desk |
| 8 | Candle | -7.75, 4.2, -6.75 | 3.5 | Bedroom |
| 9 | Candle | -6.0, 1.0, -3.5 | 3.5 | Library |
| 10 | Torch | 0.0, -1.0, -7.25 | 7.0 | Cellar |
| 11 | Torch | 8.0, 2.8, 22.75 | 7.0 | Street, by the flowerpot |
| 12 | Candle | -7.5, 1.2, 4.5 | 3.5 | Dining table |
| 13 | Torch | 0.0, 5.9, -7.25 | 7.0 | Gallery |

The garden, the west lawn and the walnut tree have no light at all. That is the point.

#### People

| Id | Name | Role | Route (feet positions, looping) | Notes |
|---|---|---|---|---|
| 1 | Gustav | Sentry | (-0.75, 0, 20.25) and (1.25, 0, 20.25) | Inside the front gate. Distracted by anything, including weather: from 0.9.0 a lure he hears in the open on his round (a blunt arrow that lands, a thrown or dropped thing, a door) sends him to look, at most 8 m from his posts (Q74, BUG-009). |
| 2 | Henrike | Patrol | (-20.25, 0, -20.25), (20.25, 0, -20.25), (20.25, 0, -15.25), (-20.25, 0, -15.25) | Garden loop. Passes the walnut tree twice per round. |
| 3 | Konrad | Patrol | (14.25, 0, -5.25), (22.25, 0, -5.25), (22.25, 0, 18.25), (14.25, 0, 18.25) | Service yard loop. Brutus's best friend. |
| 4 | Bruno | Patrol | (0.25, 0, 5.25), (0.25, 3.5, -6.25), (-7.25, 0, -3.25) | Hall, gallery and library. He skips the gallery post (Q66, since 0.8.0). In 0.8.0 his library post counted beside the library door, in the hall (Q64); from 0.9.0 he walks into the library to it again (BUG-006, Q71): a round takes about 33 s, of which about 10 s in the library (23 s in the hall only in 0.8.0). |
| 5 | Ottilie | Servant | (7.25, 0, 5.75), (10.25, 0, 1.75), (-4.25, -3, 2.25) | The cook. Kitchen and cellar. In 0.8.0 she skips the cellar post and walks between her two kitchen posts (Q66). Shouts first, asks later. From 0.9.0 a search or a chase can take her out of the kitchen through the hall door and the pantry door (BUG-006, Q71). |
| 6 | Albrecht Fuchs | Sleeper | (-9.25, 3.5, -1.75) | In bed. Wakes to loud noise, then shouts for Bruno. From 0.9.0, awake, he can walk out of the bedroom to the gallery and the guest room, and into the study and the maids' room once the study key has opened their doors (BUG-006, Q71). |

#### Animals

| Kind | Name | Position | Notes |
|---|---|---|---|
| Cat | Duchess | -10.25, 0, -18.25 | Garden. Regards the tree as hers. |
| Dog | Brutus | 21.75, 0, -22.25 | Garden, the far east corner. Large, loud, bribable with meat. |

#### Spawn and extraction

- **Spawn:** (-17.75, 0, 26.25) in the street, facing north towards the wall.
- **Extraction:** the turnip cart, x -26 to -23, y -0.5 to 2, z 24 to 30, at the west end of the street.

### Routes

Each route below is a `RouteDef` in the code. The test `mansion_routes_reach_the_box_and_the_cart` walks each one with only its own links and keys. It checks that the box can be taken, that the cart can be reached from the box, and how much loot is within reach.

Doors with the access Link (BUG-008, owner question Q73, since 0.9.0): the front gate, the front door, the kitchen door and the garden doors are shut until the thief opens one with F from a side its link allows. Looking at one shows what it is, as for a key door or a chest: the open prompt, or "barred from the inside" or "bolted from the inside" on the far side of a one-way door. Opening it shows a notice and makes the noise of a door, which guards hear as they hear any door. It stays open until a restart; a save keeps it open, and a save from 0.8.0 or earlier, which names none, loads with all four shut. Guards walk through an opened one as through a door opened with a key. The route test above counts each link as one step from end to end, even through a door that the game keeps shut; that is how BUG-008 went unseen. So `mission_level::tests::every_link_of_every_designed_route_walks_against_the_real_colliders` walks each link of each route with the real player motor against the real colliders of the level, both ways where the link is two-way, and opens a link door only where the game lets him; `a_one_way_link_door_stays_shut_from_its_far_side` checks the barred side.

| Route id | Name | Links used | Keys | Loot in reach | No kill | No knockout |
|---|---|---|---|---|---|---|
| `garden_tree` | The Walnut Tree | ivy, walnut tree, study window | none | 320 | yes | yes |
| `service_kitchen` | The Kitchen Door | kitchen door, servants' stair | service gate key, study key | 595 | yes | yes |
| `front_gate` | Gustav's Gate | front gate, coal chute, cellar stair, main stair, front door | study key | 635 | yes | no |

1. **The Walnut Tree (vertical garden route).** Climb the ivy at the west end of the street and drop onto the lawn. Wait for Henrike to pass, then climb the walnut tree to the balcony. Open the study window and take the box, the inkwell and the petty cash (305 crowns), then leave the way you came. The tankard on the garden bench makes 320. This route never enters the house below the study. It is the intended no-kill and no-knockout route: nobody stands between the tree and the window.
2. **The Kitchen Door (service-yard route).** Take the key from under the flowerpot and open the service gate. Wait behind the street wall until Konrad walks north along the kitchen side of the yard, then cross the yard behind him. Put out the torch over the kitchen door with a water arrow and lift the latch: the door is left on the latch for the cat. Ottilie works here. Once guards can walk stairs (WISH-086), time it while she is in the cellar. Since 0.8.0 she stays in the kitchen (Q66) and walks a round of about 11 s between two posts: at the pantry post (10.25, 0, 1.75) she stands about 3 s looking north at the pantry door; at the hearth post (7.25, 0, 5.75) about 2 s looking west at the servants' stair. What is timed: (a) the latch is heard every time; she comes out to look, so wait in the dark corner of the yard by the yard wall (about 12.9, 0, 7.3) until she gives up, about 25 s. (b) From the dark doorway, a blunt arrow into the kitchen's far corner by the hall door sends her there; while she looks, sneak along the north wall to the pantry door and on to the steward's desk for the study key. Keep well away from her: by the hearing rule a sneaking step on the stone floor reaches her within about 4.6 m and a walking step within about 7.8 m; in the measured runs she turned to a sneaking step 3.2 m away and to a walking step 4.1 m away. (c) Through the hall while Bruno is in the library (about 10 s of his 33 s round). (d) Up the servants' stair while Ottilie stands at the pantry post, her back to it; open the study through the linen door. (e) Back down the moment she comes to the pantry post again, into the dark of the hall door, and back through the hall while Bruno is in the library. (f) From the pantry door, when she stands at the hearth, a blunt arrow at the wall beside the hearth; while she looks, across to the kitchen door and out behind Konrad. No kill and no knockout; checked in a game run since 0.9.0: `autoplay_walks_the_kitchen_door_into_the_mansion_and_out_again` in `tests/autoplay_missions.rs` (0 alarms, the box, the inkwell and the petty cash, 305 crowns, 3:14; three runs alike).
3. **Gustav's Gate (front-gate distraction route).** Open the front gate from the street with F. It groans like a door: Gustav, 1.5 m inside, comes to stand in it for about 5 s, then goes back to his two posts, where he looks west and east for about 4 s each. Step back into the dark street until he does. A noise thrown far down the street does not reach him: the street wall muffles it, and an arrow landing 8 to 11 m away along the street leaves him on his round. A noise in the court does reach him. Since 0.9.0 Gustav is a sentry who leaves his post for a lure (owner question Q74, BUG-009): a blunt arrow that lands, a thrown or dropped thing or a door, heard in the open on his floor while he is on his round, sends him to look at his walking pace, at most 8 m from his posts; he looks around for 4 s and walks back. Before 0.9.0 an arrow that landed more than about 8.3 m from his eyes, where he still hears it (up to about 11.4 m), only turned him for about 5 s, and every try of a study on 2026-12-25 raised the alarm. The timed steps, measured in the game test from either post and counted from the moment the arrow leaves the bow: (a) after the groan, wait in the dark street until he is back at his posts, about 15 s. (b) Crouch in the street behind the wall east of the gate, about (6, 0, 25), where he cannot see you through the gateway, and stay crouched from here on: a crouched step on the cobbles reaches him within about 4.6 m, a standing step within about 8 m. (c) Lob a blunt arrow high over the wall into the west of the court, about (-8, 0, 15), 9 to 11 m from his posts: the least draw the bow looses (19.6 m/s), aimed about 77° up. It lands after about 3.9 s, and he sets off at once, at about 1.2 m/s, to a spot 8 m from his west post, about (-6.8, 0, 15.8). (d) At about 7.5 s he is 5 m from the gate: creep through it and east past (4, 0, 16) to the coal chute (6.5, 0, 9). You pass the gate at about 12 s, while he looks around at his spot (from about 10.5 s to 14.5 s), and reach the chute at about 21 s, while he walks back with his face to his posts. (e) He is back on his round at about 23 s. On his way back a second lure only turns him, unless it lands within about 8 m of him: then, as for every guard, the noise alone sends him to look. While he still looks around, any noise he hears moves his look to it and starts it afresh, as for every guard, so arrows in a row can hold him there, an arrow each time. He never looks more than 8 m from his posts. A noise from beyond a wall only turns him. Drop down the coal chute into the cellar, come up the cellar stair into the hall, take the study key from the steward's room, and climb the main stair to the gallery. The study door opens with the key. Leave by the front door: from inside, F lifts the bar; from the court the prompt only says that it is barred from the inside. This route reaches every room, the library letters and the cellar wine. Bruno's patrol crosses the hall and the gallery (in 0.8.0 the hall only, Q66), so it is no-kill but not claimed as no-knockout: the dependable answer to Bruno is a cosh. From 0.9.0 his round also enters the library (BUG-006, Q71): take the letters in the 23 s of his round that he spends in the hall, not while he walks in to his library post or stands there. Checked in game tests since 0.9.0: the way through the real doors with nobody about (`gustavs_gate_leads_through_the_real_doors_to_the_study_and_out_by_the_front_door`), Gustav at the groaning gate (`gustav_comes_to_look_when_the_gate_groans_then_goes_back_to_his_round`) and the arrow into the court and the creep past Gustav to the coal chute, from either post, with no alarm (`a_blunt_arrow_into_the_court_draws_gustav_off_and_the_thief_slips_past`). The timing past Bruno is not checked.

Purpose of the diagram: show how the areas connect and which way each link works. Labels name the link, the key or the hazard.

```mermaid
flowchart TD
    street([Street<br/>spawn])
    cart([Turnip cart<br/>extraction])
    lawn[West lawn]
    garden[Garden<br/>Henrike, Duchess, Brutus]
    balcony[Study balcony]
    court[Front court<br/>Gustav]
    yard[Service yard<br/>Konrad]
    cellar[Cellar<br/>wine]
    hall[Hall<br/>Bruno]
    kitchen[Kitchen<br/>Ottilie]
    steward[Steward's room<br/>study key]
    library[Library<br/>love letters]
    gallery[Gallery]
    maids[Maids' room]
    study[(Study<br/>Silver Reliquary Box)]
    street <-->|climb the ivy| lawn
    street <-->|distract Gustav| court
    street <-->|service gate key| yard
    street -->|walk west| cart
    lawn <-->|open lawn| garden
    yard <-->|open ground east of the house| garden
    lawn <-->|garden path| court
    garden <-->|climb the walnut tree| balcony
    balcony <-->|study window| study
    court <-->|yard arch| yard
    court -->|coal chute, one way| cellar
    cellar <-->|cellar stair| hall
    hall -->|front door, one way out| court
    yard <-->|kitchen door on the latch| kitchen
    kitchen <-->|pantry door| steward
    kitchen <-->|kitchen hall door| hall
    hall <-->|steward door| steward
    hall <-->|library door| library
    library -->|garden doors, one way out| garden
    hall <-->|main stair| gallery
    gallery <-->|study key| study
    kitchen <-->|servants' stair| maids
    maids <-->|linen door, study key| study
    classDef outside fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef inside fill:#4D392C,stroke:#2A1F18,color:#F3EBDD,stroke-width:2px
    classDef keyroom fill:#8A7346,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    classDef target fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:3px
    classDef exit fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef upper fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class lawn,garden,court,yard outside
    class cellar,hall,kitchen inside
    class steward,library keyroom
    class balcony,gallery,maids upper
    class study target
    class street,cart exit
    linkStyle default stroke:#77736B,stroke-width:2px
```

## 4. Mission 2: The Guild Warehouse

### Premise

The Harbour Guild owns a big warehouse on Salt Quay. In its office on the upper floor it keeps the Harbour Toll Seal. Whoever holds the seal can stamp a toll receipt for any cargo in the city. The guild uses it to cheat ship captains. Mother Wrenna's client wants to use it to cheat the guild. She calls that balance.

This is a smaller level than the mansion with a different problem: height. The hall is open to the rafters, the office sits above it, and the roof is the quiet way in.

The player starts at the east end of the quay.

### Objectives

| Id | Objective | Kind |
|---|---|---|
| `toll_seal` | Steal the Harbour Toll Seal from the guild office. | Required |
| `escape` | Reach the rowing boat at the quay steps. | Required |
| `smuggling_ledger` | Find the guild's second ledger, the one nobody shows the tax men. | Optional |
| `no_alarm` | Leave without anyone raising the alarm. | Optional |

Loot target: 250 crowns.

### Briefing (Mother Wrenna, 182 words)

> Back again? Good. The job: steal the Harbour Toll Seal from the guild office in the warehouse on the quay, plus two hundred and fifty crowns of cargo. Whoever holds that seal can stamp a toll receipt for any cargo in the city. The guild uses it to cheat captains. My client wants to use it to cheat the guild. I call that balance. The office is on the upper floor, under a skylight nobody has cleaned since the last king. A drainpipe in the alley goes all the way to the roof: walk into it with the forward key to climb, if you trust drainpipes. Or use the loading door: old Ewald keeps its key on a nail outside his hut and sleeps beside it, which is the guild's entire security plan. The office has its own lock, and the foreman keeps that key on his desk. There is a rumour of a second ledger, the one the guild shows nobody. Find it and I will be generous, by my standards. When you are done, a rowing boat waits by the quay steps.

### Debrief

- **Success:** "The seal, and the cargo too. The guild will be stamping apologies for a month. You are getting good at this, which worries me in the nicest way."
- **Partial:** "The seal, splendid. The cargo, less splendid. I cannot feed my cats with a seal, dear. Well, I could. They would complain."

### Loot

| Id | Item | Value | Where | Position (x, y, z) | Description |
|---|---|---|---|---|---|
| `toll_seal` | Harbour Toll Seal (target) | 150 | Office desk | 9.0, 4.8, -5.5 | Brass, heavy and smug. Turns any scrap of paper into a legal fact. |
| `customs_bribes` | Box of Bribes | 90 | Office strongbox | 5.5, 4.7, -11.0 | Labelled 'Harbour Maintenance'. The harbour has not been maintained. |
| `brass_astrolabe` | Brass Astrolabe | 80 | Office chart shelf | 10.9, 5.2, -9.5 | Finds the stars. Has never once found the foreman's lunch. |
| `amber_beads` | String of Amber Beads | 55 | Loft crate | -4.5, 5.0, -10.0 | From the far north, where the sea coughs up jewellery. |
| `pepper_sack` | Sack of Pepper | 60 | Tea chests, hall | -5.25, 1.5, -0.5 | Worth its weight in silver, and it makes guards sneeze. |
| `indigo_bricks` | Indigo Bricks | 70 | Dye crates, hall | 3.5, 1.2, -7.0 | Dye for the rich. Leaves the thief blue to the elbows. |
| `foremans_purse` | Foreman's Purse | 35 | Foreman's desk, hall | 6.5, 0.8, 2.5 | Lorenz's dice winnings. He cheats, so this is practically justice. |
| `ewalds_flask` | Ewald's Flask | 10 | Quay, behind the hut | 14.25, 0.0, 15.25 | Plum brandy. Explains the snoring. |
| `smuggling_ledger` | The Other Ledger (optional) | 0 | Loft, under a loose board | -2.25, 4.0, -11.0 | Same cargo as the official ledger, but with honest numbers. Scandalous. |
| `office_key` | Office Key | 0 | Foreman's desk, hall | 7.5, 0.8, 2.5 | On a ring with eleven other keys. This is the one with teeth marks. |
| `loading_door_key` | Loading Door Key | 0 | Nail on Ewald's hut | 9.9, 1.5, 13.25 | Hung on a nail by the hut, at exactly thief height. |
| `salt_beef` | Ship's Salt Beef (meat for Anchor, 0) | 0 | Quay, by the spawn | 16.75, 0.0, 20.25 | Cured hard enough to anchor a boat. To a dog it reads like a love letter. |

Total loot value (target included): 550 crowns.

### Fire arrows

From 0.9.0 two bundles of fire arrows lie in the warehouse (question Q65; study S4 of [plan v0.9.0](../../plans/v0.9.0.md)).
Each is a world item with an id of its own and the arrow role (`ItemRole::Arrows`). Taking one puts its arrows into the
quiver, up to 20 of a kind; arrows that do not fit are left behind with the string. In the warehouse that cannot
happen: the mission kit holds no fire arrows, and the two bundles hold 7. Fire arrows are no loot: they add nothing to
the loot of a route.

| Id | Item | Arrows | Where | Position (x, y, z) | Description |
|---|---|---|---|---|---|
| `signal_arrows` | Signal Arrows | 3 | Quay, against the chandlery's wall | 19.25, 0.0, 8.5 | Pitch-wrapped, for the guild's lookout. The chandler's boy left them against the wall with the match still smouldering and the bill tucked under it. |
| `lookouts_arrows` | Matthias's Fire Arrows | 4 | Roof, south-east corner | 10.25, 8.0, 6.25 | For warning the quay of fire. Matthias has never seen a fire. He has seen a great many gulls. |

Why there, and why so few:

- **Signal arrows (they teach the glow).** The chandlery next door sells ship's stores. The guild bought signal arrows
  there for its roof lookout, and the chandler's boy left them against the wall with the slow match smouldering. They
  lie 12.3 m ahead of the spawn, in the first view of the job and out of every light's reach, so the warm glow is what
  shows them. Both routes start west along the quay; the arrows are a short detour north from either. A use is near: Sigrun turns 3.5 m away at the east end of her round, and the dark alley
  and the roof lie ahead, where a burning arrow is the only light the thief can bring. It shows the thief too.
- **Matthias's fire arrows (a reward off the route).** The lookout keeps his own signal arrows at the far end of the
  roof, away from where he stands. The roof route goes from the drainpipe to the skylight; the bundle lies more than
  14 m off that way, in the dark above the quay. Only the roof route gets there. A use is near: from the roof edge the
  thief looks down on Sigrun's round, Ewald's hut and Anchor, and Matthias stands on the same roof.
- **The glow.** Each bundle has a slow match: a coil of cord that smoulders at one end, kept alight so a signal can be
  lit at once. The glowing end and a small warm halo show on every preset. From the medium preset up, a small light
  (25 lm, 1.2 m, no shadow map) also warms the ground around it. That light is drawn only. It is no lamp of the level,
  so the light gem, the guards and the saves never see it. A fire arrow on the string burns as before
  ([combat design](combat.md), section 11).
- **The count.** 7 arrows, 3 and 4: few enough to stay a treat, enough to see the glow on the string, light the dark
  twice and keep some for later.

### Layout

Level bounds: x -20 to 20, y -1 to 14, z -16 to 24. Floors: ground 0.0 m, upper 4.0 m, roof 8.0 m.

```text
 z=-14 +--alley end--+------------------------------------+-----------+
       |   ALLEY     |  north wall (to the eaves, 7.5 m)  |           |
 z=-12 |  (earth,    +--------------------+---+-----------+ CHANDLERY |
       |   unlit)    | LOFT (up, 4.0)     |   | OFFICE up | (solid    |
       |             | ledger, beads      |dr | seal desk |  9 m)     |
       |             | crate              |   | skylight  |           |
 z=-4  |             +-stair--------------+---+-----------+           |
       |  drainpipe  | HALL (double height, wood)         |           |
 z=0   |  (x -12.5)  | tea chests  brazier  foreman desk  |           |
 z=7.5 |             +-------[loading door]---------------+           |
 z=8   +-------------+------------------------------------+-----------+
       |                                                signal arrows |
       | QUAY (stone)            torch       Ewald's hut  key  dog    |
       |                                     (10..14, 12..15)  spawn  |
 z=22  | boat steps (x -20..-17)                                      |
       +--------------------------------- water -----------------------+
      x=-20         -12                   4  4.5        12          20
```

The roof slab covers the whole building (x -12 to 12, z -12 to 8) at 8.0 m. The skylight is the only hole in it.
Matthias's fire arrows lie on the roof above the hall's south-east corner (not drawn); the signal arrows lie on the
quay against the chandlery's wall. See [Fire arrows](#fire-arrows).

#### Rooms and floors

| Id | Floor | Surface | x | z | Notes |
|---|---|---|---|---|---|
| `quay` | 0.0 | Stone | -20 to 20 | 8 to 22 | Spawn, Ewald's hut, the boat. Sigrun patrols here. |
| `alley` | 0.0 | Earth | -20 to -12 | -14 to 8 | Dark. Closed by a 4 m wall at the north end. |
| `hall` | 0.0 | Wood | -11.5 to 11.5 | -11.5 to 7.5 | Tea chests, dye crates, the foreman's desk, the stair. |
| `loft` | 4.0 | Wood | -11.5 to 4 | -11.5 to -4 | Open edge over the hall. The ledger is under a board by the north wall. |
| `office` | 4.0 | Wood | 4.5 to 11.5 | -11.5 to -4 | Walled off from the loft and the hall. Desk, strongbox, chart shelf. |
| `roof` | 8.0 | Lead | -12 to 12 | -12 to 8 | Matthias stands lookout. |

Walls: the shell runs from x -12 to 12 and z -12 to 8, from the floor to the eaves at 7.5 m. The office has its own walls on the west (x 4 to 4.5) and south (z -4 to -3.5) on the upper floor. The chandlery next door (x 12 to 20, z -14 to 8) is a solid 9 m block.

#### Doors, hatches, stairs and climbing

| Id | Kind | Between | Position | Access |
|---|---|---|---|---|
| `loading_door` | Door | quay and hall | x -2 to 2, z 7.5 to 8 | Key `loading_door_key`. |
| `office_door` | Door | loft and office | x 4 to 4.5, z -8 to -7, upper | Key `office_key`. |
| `warehouse_stair` | Stair | hall and loft | x -11 to -9, z -4 to 2 | Link (two-way). |
| `drainpipe` | Climbable | alley and roof | x -12.5 to -12, z 0 to 0.5, 8 m | Link (two-way). |
| `skylight` | Hatch | roof and office | x 7 to 9, z -9 to -7 | Link (two-way): hang from the frame and drop to the office floor beside the desk; climb back out the same way. |

#### Lights

| Id | Kind | Position (x, y, z) | Radius | Where |
|---|---|---|---|---|
| 1 | Torch | 2.75, 2.6, 8.25 | 7.0 | Loading door |
| 2 | Torch | 9.75, 2.2, 12.25 | 7.0 | Ewald's hut |
| 3 | Candle | -18.25, 0.6, 21.25 | 3.5 | Lantern in the rowing boat |
| 4 | Brazier | 0.25, 1.0, -2.25 | 9.0 | Hall centre |
| 5 | Candle | 7.25, 1.1, 2.25 | 3.5 | Foreman's desk |
| 6 | Candle | 8.75, 5.1, -5.5 | 3.5 | Office desk |
| 7 | Candle | -8.25, 5.0, -10.75 | 3.5 | Loft |
| 8 | Torch | -15.75, 2.5, 8.25 | 7.0 | Alley mouth |

The alley beyond the mouth and the roof are dark. The guild refuses to pay for lamp oil anywhere it does not keep money.

#### People

| Id | Name | Role | Route (feet positions, looping) | Notes |
|---|---|---|---|---|
| 1 | Ewald | Sleeper | (9.25, 0, 14.25) | Night watchman, asleep beside the key. Wakes to loud noise, then pretends he never slept. |
| 2 | Sigrun | Patrol | (-14.25, 0, 10.25) and (16.25, 0, 10.25) | Walks the quay end to end. Passes the alley mouth. |
| 3 | Lorenz | Patrol | (6.75, 0, 4.25), (-6.25, 0, 4.25), (-10.25, 0, 2.75), (-10.25, 4, -4.75), (2.75, 4, -6.25) | The foreman. Hall, stair and loft, past his own desk. In 0.8.0 he skips the two loft posts and walks the hall, from beside his desk to the foot of the stair (Q66). |
| 4 | Matthias | Sentry | (-4.25, 8, -4.25) and (2.25, 8, -4.25) | Roof lookout. Mostly watches gulls. Faces the quay. A sentry like Gustav (Q74, BUG-009, from 0.9.0): a lure he hears in the open on the roof sends him to look, at most 8 m from his posts. Measured on 2026-12-25 in game runs: a blunt arrow on the roof 8.4 m west of his west post, which only turned him before, now draws him 7.5 m west, away from the skylight; one 8.7 m east of his east post draws him to about (9.75, 8, -4.25), a metre past the skylight. An arrow on the roof 7 m off sent him to look before as well; one on the quay 8 m below and 13 m away does not reach him. |
| 5 | Pieter | Servant | (10.75, 4, -6.75) and (5.25, 4, -9.75) | Night clerk in the office, counting tolls that do not add up. From 0.9.0, once the office key has opened the office door, a search or a chase can take him into the loft (BUG-006, Q71). His second post lies a quarter metre inside the reach of his strongbox on the walk grid; he arrives there all the same. His search reaches the gap between his desk and the south wall again, as in 0.7.0. |

#### Animals

| Kind | Name | Position | Notes |
|---|---|---|---|
| Dog | Anchor | 12.75, 0, 16.25 | Ewald's dog, by the hut. Barks at boots. Loves sausage. |

#### Spawn and extraction

- **Spawn:** (17.75, 0, 20.75) on the quay, facing north towards the warehouse.
- **Extraction:** the rowing boat at the quay steps, x -20 to -17, y -0.5 to 2, z 19 to 22.

### Routes

| Route id | Name | Links used | Keys | Loot in reach | No kill | No knockout |
|---|---|---|---|---|---|---|
| `roof_skylight` | The Dirty Skylight | drainpipe, skylight | none | 330 | yes | yes |
| `loading_door` | Ewald's Nail | warehouse stair | loading door key, office key | 550 | yes | no |

<<<<<<< HEAD
1. **The Dirty Skylight (roof route).** Walk west along the quay behind Sigrun and turn into the alley. Climb the drainpipe to the roof. Keep the roof ridge between you and Matthias, and lift the skylight. Drop into the office while Pieter is at the strongbox end, take the seal, the astrolabe and the bribes, and climb back out. Ewald's flask on the quay makes 330 crowns. The signal arrows lie a short detour north of the spawn, against the chandlery's wall; Matthias's fire arrows wait in the far corner of the roof. This is the intended no-kill and no-knockout route. It never sees the hall, so the ledger and the hall cargo stay out of reach.
2. **Ewald's Nail (loading door route).** Fetch the signal arrows from the chandlery's wall if you like, calm Anchor, then take the key from the nail beside the sleeping Ewald. Open the loading door when Sigrun is at the far end. Take the office key and the purse from the foreman's desk while Lorenz is upstairs, climb the stair to the loft, find the ledger, and open the office door. Leave the same way. In 0.8.0 Lorenz never goes upstairs (Q66): his first post is beside the desk and his third at the foot of the stair, so take the key and the purse while he stands at the stair, keep clear of his walk back, and climb while he is at his desk. Lorenz passes his desk on every round and the hall is lit by the brazier, so this route is no-kill but not claimed as no-knockout.
=======
1. **The Dirty Skylight (roof route).** Walk west along the quay behind Sigrun and turn into the alley. Climb the drainpipe to the roof. Keep the roof ridge between you and Matthias, and lift the skylight. Drop into the office while Pieter is at the strongbox end, take the seal, the astrolabe and the bribes, and climb back out. Ewald's flask on the quay makes 330 crowns. From 0.9.0 a blunt arrow or a thrown thing on the west of the roof, 8 to 11 m from Matthias, draws him away from the skylight, and one east of the skylight draws him to it (BUG-009). The route makes no such noise itself, so it plays as before: the warehouse autoplay run, which walks this route, keeps its one alarm. This is the intended no-kill and no-knockout route. It never sees the hall, so the ledger and the hall cargo stay out of reach.
2. **Ewald's Nail (loading door route).** Calm Anchor, then take the key from the nail beside the sleeping Ewald. Open the loading door when Sigrun is at the far end. Take the office key and the purse from the foreman's desk while Lorenz is upstairs, climb the stair to the loft, find the ledger, and open the office door. Leave the same way. In 0.8.0 Lorenz never goes upstairs (Q66): his first post is beside the desk and his third at the foot of the stair, so take the key and the purse while he stands at the stair, keep clear of his walk back, and climb while he is at his desk. Lorenz passes his desk on every round and the hall is lit by the brazier, so this route is no-kill but not claimed as no-knockout.
>>>>>>> wip/doors

Purpose of the diagram: show how the areas connect and which way each link works. Labels name the link, the key or the hazard.

```mermaid
flowchart TD
    spawn([Quay, east end<br/>spawn])
    boat([Rowing boat<br/>extraction])
    quay[Quay<br/>Sigrun]
    hut[Ewald's hut<br/>Ewald, Anchor, door key]
    alley[Alley<br/>dark]
    roof[Roof<br/>Matthias]
    hall[Hall<br/>Lorenz, office key]
    loft[Loft<br/>other ledger]
    signal[Signal arrows<br/>slow match]
    lookout[Matthias's fire arrows<br/>far corner]
    office[(Office<br/>Harbour Toll Seal, Pieter)]
    spawn <-->|walk west| quay
    quay <-->|past Anchor| hut
    quay -->|quay steps| boat
    quay <-->|alley mouth| alley
    alley <-->|climb the drainpipe| roof
    roof <-->|skylight| office
    quay <-->|loading door key| hall
    hall <-->|warehouse stair| loft
    loft <-->|office key| office
    quay <-->|chandlery wall| signal
    roof <-->|across the dark roof| lookout
    classDef outside fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef inside fill:#4D392C,stroke:#2A1F18,color:#F3EBDD,stroke-width:2px
    classDef keyroom fill:#8A7346,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    classDef target fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:3px
    classDef exit fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef upper fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class quay,alley outside
    class hall inside
    class hut,signal,lookout keyroom
    class roof,loft upper
    class office target
    class spawn,boat exit
    linkStyle default stroke:#77736B,stroke-width:2px
```

## 5. Open points

- The tutorial yard is still built by `rr_game`'s own blueprint, so `campaign::layout(MissionId::Tutorial)` returns `None`.
- `rr_game` builds these layouts into geometry in `crates/rr_game/src/mission_level/`, from boxes with kinds, links with feet positions, and spawn data for people, animals and items.
- Animal spawns use `campaign::layout::AnimalKind` (`Cat`, `Dog`). The animal behaviour rules are a separate module; the game crate maps one to the other.
- The reachability check treats doors as walkable openings and links as instant moves. It does not model light, noise or patrol timing. Whether a route is fun under patrols is checked by playtests (MSN-004).
- The no-kill and no-knockout flags are design claims, not proofs. The tests check only that each mission has at least one route with each flag.
