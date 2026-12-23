# Animals: cats and dogs

Purpose: describe the rules for cats and dogs in `rr_core::animal`, their numbers, and how they feed the guards' hearing.
Owner wishes: WISH-006 (cats), WISH-007 (dogs), WISH-008 (first-encounter explanation), see `docs/decisions/0002-owner-wishes.md`.
The rules extend AI-001 and AI-006 from the vision: animals do not alert guards directly, they make sounds, and guards hear those sounds through the normal hearing rules.

## 1. How the game uses the rules

The pattern is the same as for the guard brain in `rr_core::ai`:

1. Each fixed tick the game builds an `AnimalPerception` for every animal: player position, player visibility (from `stealth::player_visibility`), player motion and stance, line of sight, a bump flag, the noises of this tick as perceived at the animal (`stealth::perceive`), the meat the dog can smell (`meat_scent > 0`) and the bodies it can see or smell.
2. It calls `animal::tick(&mut animal, &perception, dt)`.
3. It applies the `AnimalOutput`: walk to `desired_move` at `speed`, look at `face`, play `emote` with its subtitle (`AnimalEmote::line`), deliver `noise` to every guard (and to other animals, which ignore it), and chew the piece within `MEAT_MATCH_RADIUS` of `chewing` on the same floor when it is set (`rr_game` `animals::chew` on the meat entities; `chew_meat` does the same on a plain list).
4. It writes the new `pos` and `facing` back into the `Animal`.

All distances are horizontal, so eye height does not matter. Meat is the one exception: a dog smells, reaches and chews only meat on its own floor (`same_floor`: less than `FLOOR_GAP` = 1 m apart in height), so meat on a loft, roof or balcony above it is neither smelled nor eaten through the floor. Every random choice (stroll spots, naps, leg rubs, subtitle variants) uses the animal's own seeded `SplitMix64`, so a replay or a loaded save gives the same result.

## 2. Sounds and the guards

A hiss, scream, growl or bark is a `NoiseEvent` of kind `NoiseKind::Animal(AnimalSound)` at the animal's position. Its loudness at the source sits on the same scale as every other sound:

| Sound | Loudness | Typical effect |
|---|---|---|
| Hiss | 0.4 | Heard by a guard within about 6 m (threshold 0.12). A warning for the player, rarely a problem. |
| Growl | 0.3 | Heard by a guard within about 4.5 m. |
| Bark | 1.5 | Perceived about 0.3 at 8 m: a guard there turns to investigate. |
| Scream | 1.8 | Perceived about 0.52 at 6 m: a guard there investigates, but does not raise the alarm. |

Perceived loudness is `loudness * 16 / (16 + d²)`, where `d` is the straight-line distance in metres from the animal on the floor to the guard's ears (1.7 m up). The figures above include that height.

Guards treat the sound like any other noise: suspicion rises up to `ai::NOISE_SUSPICION_CAP` and they walk to where they heard it, with the usual position error. A sound alone never confirms the player. Animals ignore animal sounds, so two dogs never bark at each other forever and a barking dog cannot set off a cat.

## 3. Cats

A cat strolls between spots near its home, naps and grooms. Annoyance (`Animal::agitation`, 0 to 1) decides its mood.

### 3.1 Annoyance

| Cause | Change |
|---|---|
| Player runs in line of sight within 5 m | +0.35 per second |
| Player moves upright within 1.5 m (seen or not) | +0.25 per second (adds to running) |
| Player bumps into the cat | +0.5 at once |
| Startling noise (arrow impact, thrown object, body drop, shout, landing) at perceived loudness 0.15 or more | +0.5 times perceived loudness |
| Player waits within 5 m (stands still, or crouches without running) | -0.2 per second |
| Anything else | -0.05 per second |

Footsteps are already covered by the movement rules, doors are normal household noise, and animal sounds are ignored. Waiting near a cat calms it four times faster than walking away.

### 3.2 States

| State | Behaviour |
|---|---|
| Strolling | Walks at 0.6 m/s to a random spot 1 to 4 m from home. On arrival: 20% nap (15 to 30 s), 30% groom (4 to 8 s), otherwise the next spot. If the player stands still within 4 m, the next spot is 1 m in front of the player (curiosity). |
| Napping, Grooming | Stays put until the timer runs out. |
| Wary | Watches the player. Meows on entry. |
| Hissing | Hisses (noise 0.4) on entry and every 2.5 s. |
| Screaming | Screams (noise 1.8) once, then runs home at 3.5 m/s. Screaming is cathartic: annoyance drops to 0.5. |
| Approaching | Walks at 0.4 m/s up to a still player. |
| RubbingLegs | Rubs the player's legs for 4 s, then purrs and strolls on. |

Leg rubs: only while the cat is calm (annoyance below 0.15) and not wary. The player must stand still within 1.5 m. Every 3 s of stillness the cat rolls a 40% chance. Any movement resets the count and ends an approach or a rub.

```mermaid
%%{init: {'theme': 'base', 'themeVariables': {'primaryColor': '#77736B', 'primaryTextColor': '#FBF7EE', 'primaryBorderColor': '#4D392C', 'lineColor': '#4D392C', 'textColor': '#2B2118', 'edgeLabelBackground': '#EDE6D8', 'fontFamily': 'Georgia, serif'}}}%%
stateDiagram-v2
    direction LR
    [*] --> Strolling
    Strolling --> Napping : arrived, roll below 0.2
    Strolling --> Grooming : arrived, roll below 0.5
    Napping --> Strolling : nap timer over
    Grooming --> Strolling : grooming timer over
    Strolling --> Approaching : player still within 1.5 m for 3 s, 40 percent roll
    Napping --> Approaching : same rub roll
    Grooming --> Approaching : same rub roll
    Approaching --> RubbingLegs : within 0.4 m, rub emote
    Approaching --> Strolling : player moves or is over 3 m away
    RubbingLegs --> Strolling : 4 s over (purr) or player moves
    Strolling --> Wary : annoyance reaches 0.3, meow
    Napping --> Wary : annoyance 0.3, meow
    Grooming --> Wary : annoyance 0.3, meow
    Approaching --> Wary : annoyance 0.3, meow
    RubbingLegs --> Wary : bumped or annoyed, meow
    Wary --> Strolling : annoyance below 0.15
    Wary --> Hissing : annoyance reaches 0.6, hiss noise 0.4
    Hissing --> Hissing : every 2.5 s, hiss noise 0.4
    Hissing --> Wary : annoyance below 0.3
    Hissing --> Screaming : annoyance reaches 1.0, scream noise 1.8
    Screaming --> Wary : home reached, or 8 s of fleeing

    classDef calm fill:#555D43,stroke:#4D392C,color:#F5EFE3
    classDef rest fill:#40566A,stroke:#4D392C,color:#F5EFE3
    classDef warn fill:#8A7346,stroke:#4D392C,color:#FBF7EE
    classDef alarm fill:#713C36,stroke:#4D392C,color:#F5EFE3
    classDef friend fill:#CF9751,stroke:#4D392C,color:#2B2118
    class Strolling calm
    class Napping,Grooming rest
    class Wary warn
    class Hissing,Screaming alarm
    class Approaching,RubbingLegs friend
```

Colours: moss for normal activity, woad for resting, ochre for watching, madder for sounds that guards may hear, candle amber for friendly contact.

## 4. Dogs

A dog guards a post. Suspicion (`Animal::agitation`, 0 to 1) climbs a ladder of states. Climbing makes a sound; climbing down is silent. Barking and Chasing share one bark rhythm.

### 4.1 Senses

| Sense | Rule |
|---|---|
| Smell | Strength `1 - distance / 8 m`, halved when a wall is in between (no line of sight). Light plays no part, so smell works in the dark. +0.3 suspicion per second at full strength. |
| Sight | Needs line of sight, the player within 12 m and in front of the dog (the half-space it faces). Strength `2 * visibility * (1 - distance / 12 m)`, capped at 1. +0.9 per second at full strength. Darkness lowers visibility and so helps. |
| Hearing | Every sound except animal sounds, at perceived loudness 0.1 or more. +0.25 times perceived loudness, and the dog remembers where it came from. |
| Nothing sensed | -0.12 per second. |

When the dog smells or sees the player, the player's spot becomes its clue (`last_known`); this beats a sound in the same tick.

### 4.2 The ladder and other states

| State | Enter at | Behaviour |
|---|---|---|
| Patrolling | below 0.2 | Walks at 1.2 m/s to a point 0.5 to 3 m from its post, waits 3 s, picks the next. |
| Sniffing | 0.2 | Walks at 0.8 m/s to the clue. |
| Suspicious | 0.45 | Stands, faces the clue, growls (noise 0.3) on entry. |
| Barking | 0.7 | Faces the clue and barks (noise 1.5) on entry from a lower state and every 2 s. |
| Chasing | 0.95 and senses the player now | Runs at 4 m/s at the player, barking every 2 s. Stops 1.5 m short. Never goes farther than 12 m from its post. Never bites in this version. |
| SeekingMeat | smells meat | Forgets the player (suspicion 0) and runs to the nearest piece. |
| Eating | within 0.6 m of the meat | Chews; ignores the player completely. |
| Friendly | meal over | Ignores the player for 45 s, then patrols again. |

```mermaid
%%{init: {'theme': 'base', 'themeVariables': {'primaryColor': '#77736B', 'primaryTextColor': '#FBF7EE', 'primaryBorderColor': '#4D392C', 'lineColor': '#4D392C', 'textColor': '#2B2118', 'edgeLabelBackground': '#EDE6D8', 'fontFamily': 'Georgia, serif'}}}%%
stateDiagram-v2
    direction LR
    [*] --> Patrolling
    Patrolling --> Sniffing : suspicion reaches 0.2
    Sniffing --> Suspicious : suspicion reaches 0.45, growl noise 0.3
    Suspicious --> Barking : suspicion reaches 0.7, bark noise 1.5
    Barking --> Barking : every 2 s, bark noise 1.5
    Barking --> Chasing : suspicion reaches 0.95 and senses player
    Chasing --> Chasing : every 2 s, bark noise 1.5
    Chasing --> Barking : player no longer sensed
    Barking --> Suspicious : suspicion falls (silent)
    Suspicious --> Sniffing : suspicion falls (silent)
    Sniffing --> Patrolling : suspicion falls (silent)
    Patrolling --> Barking : new body seen, suspicion at least 0.7, bark
    Sniffing --> Barking : new body seen, bark
    Suspicious --> Barking : new body seen, bark
    Patrolling --> SeekingMeat : smells meat, suspicion set to 0
    Sniffing --> SeekingMeat : smells meat
    Suspicious --> SeekingMeat : smells meat
    Barking --> SeekingMeat : smells meat
    Chasing --> SeekingMeat : smells meat
    SeekingMeat --> Eating : within 0.6 m, chew emote
    SeekingMeat --> Patrolling : meat gone, or 15 s without reaching the piece (whine)
    Eating --> Friendly : piece eaten, or 12 s
    Friendly --> SeekingMeat : smells more meat
    Friendly --> Barking : new body seen
    Friendly --> Patrolling : 45 s over

    classDef calm fill:#555D43,stroke:#4D392C,color:#F5EFE3
    classDef search fill:#77736B,stroke:#4D392C,color:#FBF7EE
    classDef warn fill:#8A7346,stroke:#4D392C,color:#FBF7EE
    classDef alarm fill:#713C36,stroke:#4D392C,color:#F5EFE3
    classDef chase fill:#4D392C,stroke:#CF9751,color:#F5EFE3
    classDef meat fill:#CF9751,stroke:#4D392C,color:#2B2118
    classDef friend fill:#40566A,stroke:#4D392C,color:#F5EFE3
    class Patrolling calm
    class Sniffing search
    class Suspicious warn
    class Barking alarm
    class Chasing chase
    class SeekingMeat,Eating meat
    class Friendly friend
```

Barking and Chasing share one bark every 2 s: switching between them adds no bark. A Barking or Chasing dog that sees a new body barks again at once. The diagram leaves out direct jumps of more than one rung (a strong scent can take a patrolling dog straight to Barking); the table above is the full rule.

Colours: moss for patrol, limestone for sniffing, ochre for the quiet growl, madder for loud barking, oak with an amber edge for the chase, candle amber for meat, woad for a friendly dog.

Priorities in one tick, highest first: eating, meat, a new body, friendliness, the player.

## 5. Meat

- `MeatPiece { pos, remaining }` holds 6 s of chewing. The player throws or drops it; the game keeps the list.
- The game lists in `AnimalPerception::meat` every piece with `meat_scent(dog, meat, &occlusion) > 0`. Meat smells up to 10 m, halved through walls; the wall test runs 0.3 m above the floor, so the floor itself never blocks scent. Meat 1 m or more above or below the dog has no scent at all.
- The dog runs to the nearest piece. Within 0.6 m on the same floor it starts eating and reports the piece in `AnimalOutput::chewing`; the game chews that piece (`animals::chew` on the meat entities, or `chew_meat(&mut pieces, at, dt)` on a plain list) and removes it when it is gone. Two dogs on one piece finish it twice as fast.
- When the piece is gone the dog becomes Friendly for 45 s.

## 6. First encounter

`FirstEncounters { met_cat, met_dog }` is saved with the game. When `noticed_by_player(animal, player_pos, line_of_sight)` is true (line of sight and within 8 m), the game calls `FirstEncounters::notice(kind)`. It returns the mentor's explanation the first time per kind and `None` after that:

- Cat: "A cat: it owns this house, and the merchant only pays the rent. Stand still and it calms down, but run past it and it will scream your name to every guard in earshot."
- Dog: "A guard dog: a nose with legs and a grudge. It smells you even in the dark, but its loyalty costs exactly one piece of meat, so throw some with {throw_meat} and it forgets you exist." The game puts the player's throw key in place of `{throw_meat}` (G by default).

Older saves without the record load with both flags false.

## 7. Edge cases

| Case | Rule |
|---|---|
| Meat thrown out of reach (behind a fence, on a shelf) | After 15 s of seeking a piece the dog whines, gives up and ignores that piece (and any piece within 0.5 m of it) for good. Other pieces still work: when a nearer piece takes over, it gets its own 15 s. |
| Meat taken away while the dog walks to it | The dog patrols again. |
| A meal that never ends (the game never finishes the piece) | After 12 s the dog is Friendly anyway and ignores that piece. |
| Cat cornered (cannot reach home) | After 8 s of fleeing it stops and turns Wary. |
| Cat bumped while rubbing legs | Annoyance +0.5: it turns Wary at once. |
| Dog sees a body | Each body counts once (`ai::remember_bodies`, shared with the guards: a body seen within `ai::BODY_MATCH_RADIUS` across the floor and `ai::BODY_MATCH_HEIGHT` up or down of a known one is that body): suspicion jumps to at least 0.7 and the dog barks at the body, even when Friendly. A known body is not news. A known body that moves in view (the player carries it) stays the same body, because the dog's memory of it moves along; it does not set off a new bark every metre. The dog remembers at most 32 bodies (`ai::MAX_KNOWN_BODIES`) and forgets the oldest first. |
| Chasing dog loses the player | Drops to Barking; it never chases on sound alone. |
| Player beyond the leash | The dog stops at 12 m from its post and barks from there. |
| Negative or zero `dt` | Counts as zero; nothing advances. |
| Save and load | Everything is in `Animal` (state, timers, targets, clues, ignored meat, known bodies and the generator state) and serialises with serde. A loaded animal continues exactly like the original; tests tick both side by side mid-flight and mid-meal. Names are Unicode-safe. |

## 8. Tests

Rule tests live next to the code in `crates/rr_core/src/animal/`. The owner-wish acceptance tests are named `wish006_*`, `wish007_*` and `wish008_*`:

- WISH-006: running next to a cat ends in a scream after 1.75 s; the scream makes a guard 6 m away investigate; waiting nearby calms a cat four times faster; a leg rub happens only when calm.
- WISH-007: a bark makes a guard 8 m away investigate; meat turns a chasing dog into a friend.
- WISH-008: the explanation shows once per kind and survives a save.

## 9. In the game

The `rr_game` module `animals` puts the rules into the world. Its unit and headless tests are in `crates/rr_game/src/animals/tests.rs` and `animals/model/tests.rs`.

| Part | What the game does |
|---|---|
| Placement | `campaign::animals(mission)` lists the animals of a level: Grimalkin (cat) in the tutorial yard, Duchess (cat) and Brutus (dog) in the mansion garden, Anchor (dog) on the warehouse quay. Each dog level has one piece of meat as a pickup (item role `Bait`): the ham hock on the garden bench and the salt beef on the quay. The animals spawn in the `LevelBuild` schedule, so a level swap removes them with the rest of the level. |
| Body | Seven pivoted parts built from real shapes (`animals::model`; the meat is a prop, `models::props::meat`): torso, head, tail and four legs. The posture follows the state (lying, head down, alert, arched back, standing); legs swing in a walk cycle, the body bobs and the tail sways, faster when alert. |
| Tick order | In `FixedUpdate`, after the player and the stealth bridge and before `guard_think`: collect this tick's `Noise` messages, think, move, notice. A scream or bark is therefore heard by the guards in the same tick. |
| Walking | Paths on the guards' `NavGrid`, refreshed every 0.75 s towards a moving goal. A goal with no path is dropped, so a strolling animal picks another spot. Turn rate 6 rad/s. |
| Bump | The player touches an animal within 0.3 m plus the animal's body radius, on the same floor (less than 1 m height difference). A bump is the start of a touch while the player moves. |
| Sounds | Each emote plays its own synthesised sound at the animal (three takes each, Effects bus) with a caption subtitle under the animal's name. The caption shares the bark line with the guards but never replaces a guard line that is still showing (`Subtitles::caption`); the sound still plays. A leg rub is the purr plus the subtitle `*rubs against your legs*`. |
| Meat | **G** (`Action::ThrowMeat`) tosses a carried piece up to 3 m ahead along a short arc (0.45 s), 0.15 m short of a wall, onto the floor below. The landing is an `Impact` of kind `Meat`, so it makes a small noise and a slap. The piece then lies as a `Meat` entity until it is chewed up. No meat, dead, or carrying a body: no throw. |
| First encounter | `notice_animals` waits until Benedikt is not talking, then shows the note for the first kind the player notices. `Encounters` holds the flags; a new game resets them. |
| Save and load | Save format version 4 holds every `Animal`, the meat on the floor (a piece in the air counts as landed) and the encounter flags. A load puts the animals back, resets their paths, starts an animal the player stands against as already touching (so the load is no bump), lays the meat down without a slap and only ever adds encounter flags. Version 3 files load with the animals as the level made them. Each animal has a stable id in the level data (`AnimalDef::id`, unique per level, checked by `check_layout`). A saved animal goes back only into the body with the same id and kind; otherwise it starts as the level made it, so an edited level never puts a cat's brain into a dog. Its random seed comes from the id, not its place in the list. |
| Autoplay | The warehouse route picks up the salt beef first and throws it towards Anchor's post before it sneaks west. The mansion route (the walnut tree) takes no meat: Brutus's post in the far east corner of the garden is well away from the tree. `tests/autoplay_missions.rs` plays both missions to the end with the animals in place. |

Game tests for the owner wishes: `a_screaming_cat_is_heard_by_a_nearby_guard` and `a_calm_cat_startled_by_the_same_thud_stays_quiet` (WISH-006), `thrown_meat_turns_a_barking_dog_into_a_friend` and `a_dog_barks_at_a_body_it_finds` (WISH-007), `the_note_waits_for_the_mentor_and_shows_once_per_kind` and `animals_meat_and_notes_survive_a_quicksave_and_load_quietly` (WISH-008), `a_level_swap_replaces_the_animals_and_clears_the_meat`; sound analysis in `audio::synth::animal_tests`.
