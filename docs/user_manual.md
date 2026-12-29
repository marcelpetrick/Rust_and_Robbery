# Rust & Robbery: user manual

This manual tells you how to install and play Rust & Robbery.
Each step is short. Each step tells you what you see when it is done.

> "Read the manual, apprentice. Then read it again. Then steal it. A thief should own a manual." — Old Benedikt

![The practice yard at night](screenshots/tutorial-yard.png)

## Contents

- [1. What the game is](#1-what-the-game-is)
- [2. Install and first start](#2-install-and-first-start)
- [3. Controls](#3-controls)
- [4. The screen](#4-the-screen)
- [5. Light and shadow](#5-light-and-shadow)
- [6. Sound and surfaces](#6-sound-and-surfaces)
- [7. Guards and their moods](#7-guards-and-their-moods)
- [8. Tools](#8-tools)
- [9. Map and journal](#9-map-and-journal)
- [10. Saving and loading](#10-saving-and-loading)
- [11. Tutorial walkthrough](#11-tutorial-walkthrough)
- [12. Missions](#12-missions)
- [13. Animals](#13-animals)
- [14. Tips](#14-tips)
- [15. Troubleshooting](#15-troubleshooting)
- [16. How this manual is made](#16-how-this-manual-is-made)

## 1. What the game is

Rust & Robbery is a first-person stealth game set in a medieval town.
You are a thief. You do not fight your way in. You sneak in, take the loot and leave unseen.

- **The world is grounded.** No magic, no glowing runes. Candles, torches, stone and mud.
- **The people are not.** Guards talk to themselves. Your mentor is rude. The item descriptions are worse.
- **Darkness is your friend.** Guards see you in light and hear you on loud floors.
- **Violence is a poor plan.** Missions pay for loot and objectives. They pay nothing for knockouts or kills.

The game starts with a tutorial: **Old Benedikt's Practice Yard**.
Old Benedikt is your mentor, and teaches by doing, and by complaining.

The places are furnished like real ones. Outside there are oaks, birches, pines, bushes and hedges. Inside there are
four-poster beds and straw pallets, shelves with pots, hanging pans, braziers with live flames, torches in iron
brackets, barrels, crates, plank doors, ladders and knotted ropes. All of them are part of the game: you hide in bushes,
climb ladders and take cover behind crates.

## 2. Install and first start

### Install from a release

Each release has archives for Linux and Windows, a checksum file and, for each system, two parts lists (SBOMs, see
[Check the parts list](#check-the-parts-list-sbom)).

1. Open the [latest release](https://github.com/marcelpetrick/Rust_and_Robbery/releases/latest).
2. Download the archive for your system:
   - Linux: `rust_and_robbery-v<version>-x86_64-unknown-linux-gnu.tar.gz`
   - Windows: `rust_and_robbery-v<version>-x86_64-pc-windows-msvc.zip`
3. Download `SHA256SUMS.txt` into the same folder.
4. Check the download.
   - Linux: run `sha256sum -c SHA256SUMS.txt --ignore-missing`.
     You see `OK` after the archive name.
   - Windows (PowerShell): run `Get-FileHash -Algorithm SHA256 <archive>.zip`.
     Compare the hash with the line for that file in `SHA256SUMS.txt`. They are the same.
   - If the check fails, delete the archive and download it again. Do not run it.
5. Unpack the archive. You see a folder with the game program in it.

### Check the parts list (SBOM)

An SBOM (software bill of materials) lists the parts built into the program: each Rust library the program uses on
that system, the two fonts and every photo-scanned texture, with its version, licence, source and SHA-256 checksum.
Three kinds of parts are not listed:

- the libraries that only build scripts use (small programs that run before the game is compiled), for example `cc` and
  `pkg-config`;
- the Rust standard library, which every Rust program contains;
- the system libraries the game loads when it starts, for example the sound and graphics drivers.

The macro libraries (for example `serde_derive`) also run only while the game is compiled, but they are listed, with the
libraries they use, as in the licence notices of the game.

Each system has the same list in two standard formats. Take the one your tool reads:

| File | Format | Take it for |
|---|---|---|
| `rust_and_robbery-v<version>-<system>-sbom.spdx.json` | SPDX 2.3 (JSON) | Licence checks and tools that ask for SPDX. |
| `rust_and_robbery-v<version>-<system>-sbom.cdx.json` | CycloneDX 1.5 (JSON) | Security scanners that look up known flaws, for example OWASP Dependency-Track. |

`<system>` is `x86_64-unknown-linux-gnu` (Linux) or `x86_64-pc-windows-msvc` (Windows). Both files of one system name
the same parts. The release pipeline checks this, and checks both files against the official format rules, before it
publishes them.

1. Download the SBOM file and `SHA256SUMS.txt` into the same folder.
2. Linux: run `sha256sum -c SHA256SUMS.txt --ignore-missing`. You see `OK` after the SBOM file name.
3. Open the file in a text editor and search for `IMFellEnglish-Regular.ttf`. You find the font with its licence
   `OFL-1.1`.

### First start

1. Start the game.
   - Linux: run `./rust_and_robbery` in the unpacked folder.
   - Windows: double-click `rust_and_robbery.exe`.
2. The window opens at a tavern table: the main menu. **New game** is selected.

   ![The tavern main menu](screenshots/main-menu.png)

3. Press **Enter**. The briefing of the tutorial appears. Press **Enter** again.
4. You stand in the practice yard at night. Old Benedikt starts talking. The words appear as subtitles at the bottom.
5. Move the mouse. The view turns. The game has captured the mouse.
6. To get the mouse back, press **Esc**. The parchment pause card opens over the stopped game.

   ![The parchment pause card over the level](screenshots/pause-card.png)

### Who made the game: the About page

1. In the main menu, press **S** or the Down arrow until **About** is underlined. It is the row above **Quit**.
2. Press **Enter**. The About page opens. It shows the version line, the makers (Garlic Buddies),
   the author Marcel Petrick and the mail address `mail@marcelpetrick.it`,
   the project page `https://github.com/marcelpetrick/Rust_and_Robbery`, the license (GPL-3.0-or-later),
   the fonts, where art and sound come from, and the Rust version and libraries the game is built with.
3. Press **Enter** on **Open the project page**. Your web browser opens the project page.
   If no browser can start, or the browser program reports an error, the page says "Could not open the browser. The address is shown above."
   Type the address from the page into a browser yourself.
4. Press **Esc**, or click **Back**, to return to the main menu.

![The About page with the makers and the libraries](screenshots/about.png)

Runs with `--headless`, `--offscreen`, `--frames`, `--screenshot`, `--script` or `--autoplay` never start a browser.
They print the address on standard output instead, after `link: not opened in this run:`.

### Graphics quality

The game has four graphics presets: `low`, `medium`, `high` (the default) and `ultra`.
Each lower preset leaves out effects:

- `high` leaves out the temporal smoothing, the sharpening, the contact shadows and the larger moon shadow map of
  `ultra`. Its corner shadows (ambient occlusion) use fewer samples, and it has three shadow-casting torches instead
  of six.
- `medium` leaves out the corner shadows (ambient occlusion). It smooths edges with 4x MSAA and has two
  shadow-casting torches.
- `low` leaves out the torch shadows, the vignette and the kerb stones in the yard. It smooths edges with FXAA and has
  a smaller moon shadow map.

On the graphics card of the busy test machine, `low` drew 1.4 to 2.2 times as many frames per second as `high`, `medium`
only a little more than `high`, and `ultra` about two thirds of `high`. The figures are in
[the graphics design, section 7](design/graphics.md#7-results). On your machine the FPS counter shows it.
What each preset turns on: [the graphics design](design/graphics.md#2-the-presets).

To choose a preset in the game:

1. In the main menu, press **S** or the Down arrow until **Graphics** is underlined. It is the row below **Controls**.
2. Press **Enter**. The Graphics page lists the four presets, each with one line on what it does. The preset in use
   says "(in use)".

   ![The Graphics page with the four presets](screenshots/graphics.png)

3. Press **S** or **W** to pick a preset and press **Enter**, or click the preset. The game uses the new preset at
   once, and "(in use)" moves to that preset. The menu itself looks the same; you see the new preset as soon as a
   level is on screen.
4. Look at the FPS counter in the upper-left corner when you play. If the number stays below 30, choose the next lower
   preset.
5. Press **Esc**, or click **Back**, to return to the main menu.

The game saves the choice with your campaign progress, so the next start uses it too. A new game keeps it.

You can also give the preset for one run on the command line, for example `./rust_and_robbery --quality ultra`
(Windows: `rust_and_robbery.exe --quality ultra`). That run uses it and does not save it. The Graphics page then marks
the saved preset "(saved)" and says that it returns at the next start.

To measure how fast a preset draws, time a run without a window. `--uncapped` lifts the cap of 60 frames per second
that such runs have, and waits for the graphics card after each frame:

1. Run `./rust_and_robbery --offscreen --frames 600 --quality high --uncapped`.
2. Wait until the game ends by itself. It prints a line that starts with `render:`, for example
   `render: 540 frames after warm-up in 20.0 s, 27.0 FPS`. The first 60 frames are left out.
3. Run it again with the other presets and compare the FPS figures.

In a window, `--uncapped` changes nothing: the window follows the screen's refresh rate. A timed run takes no
picture: `--uncapped` with `--screenshot` stops with an error at the start.

## 3. Controls

These are the default bindings. Several keys can do the same thing.
The main menu entry **Controls** shows the keys and buttons in the game. It leaves out mouse look, Quit (Q) and the
guard debug overlay (F3).

![The controls page with every key](screenshots/controls.png)

| Action | Default input |
|---|---|
| Walk forwards | W or Up arrow |
| Walk backwards | S or Down arrow |
| Step left | A or Left arrow |
| Step right | D or Right arrow |
| Look around | Mouse |
| Jump, or mantle when facing a ledge | Space |
| Crouch (hold) | Left Ctrl, Right Ctrl or C |
| Sprint (hold) | Left Shift or Right Shift |
| Lean left (hold) | Q |
| Lean right (hold) | E |
| Interact: pick up (an arrow you shot too), use a door, pinch out a candle, open a chest (tap: fast and loud, hold: slow and quiet) | F |
| Primary weapon action (click to cut or cosh, hold to thrust with the sword; hold to draw the bow, release to shoot) | Left mouse button |
| Block, or ease the bow (hold with the sword in hand; press with the bow drawn) | Right mouse button |
| Equipment slot 1: blackjack | 1 |
| Equipment slot 2: sword | 2 |
| Equipment slot 3: bow | 3 |
| Broadhead arrow (also takes the bow in hand) | 4 |
| Water arrow | 5 |
| Fire arrow | 6 |
| Blunt arrow | 7 |
| Poison arrow | 8 |
| Next arrow type | Mouse wheel down |
| Previous arrow type | Mouse wheel up |
| Eat something from the satchel | H |
| Throw a piece of meat for a dog | G |
| Map | M |
| Lessons and tasks at a glance (the game goes on) | Tab |
| Journal: the task, a hint and what is done (the game stops) | J |
| Quicksave | F5 |
| Quickload | F9 |
| Restart (on the death screen and in the pause menu) | R |
| Pause and free the mouse | Esc |
| Quit the game (in the pause menu only; while you play, Q leans left) | Q |
| Guard debug overlay: view cones and each guard's state | F3 |

Look options, as shipped:

- Mouse sensitivity: 0.0022 radians of turn per pixel of mouse movement.
- Vertical look is not inverted.
- Crouch is held, not toggled. Let go of the key and you stand up again, if there is room.

### Climbing

Ladders, knotted ropes, ivy, drainpipes and climbable trees all work the same way. There is no climb key.

1. Walk into it with **W** and keep walking. You climb 2 m a second. **S** takes you down. **A** and **D** move you a
   little to the side.
2. Let go of the keys and you hang where you are.
3. At the top, keep walking. You step off onto the top without a landing noise.
4. **Space** pulls you up onto a ledge in front of you. With no ledge there, Space kicks you off and you fall.

To mantle, face a ledge up to 1.6 m above your feet and press **Space**. You are up in about half a second.

You can see it worked: the status line says `climbing`, or `climbing up` while you mantle.

## 4. The screen

The screen stays almost empty. Everything on it has a job.

| Where | What you see | What it tells you |
|---|---|---|
| Top left | `FPS 60` | Frames per second. `FPS --` means the game is still measuring. |
| Centre | A small pale dot | Where you aim and what you interact with. |
| Bottom centre | A round gem in a brass ring | The **light gem**. How lit you are. See [Light and shadow](#5-light-and-shadow). |
| Above the gem | A dark panel with text | **Subtitles.** Spoken lines, written as `Speaker: text`. One line at a time. |
| Bottom left | `Standing, still \| Health 100/100 (unhurt) \| Hands empty` | Your stance, how you move, your health, and what is in your hand: `Hands empty`, `Blackjack`, `Sword`, or the bow with the arrow type and count, for example `Bow: Water x20`. Meat you carry for dogs comes last, for example `\| Meat x1`. |
| Middle | The parchment pause card | The game is paused. Choose **Resume** or press **Esc** to play on. |
| Middle | The parchment journal card | The journal is open and the game is paused. Press **J** or **Esc** to play on. See [Map and journal](#9-map-and-journal). |
| Top centre | `Journal updated (J)` | The journal has news: a lesson or a task is ticked off. Press **J** to read it. |

The status line changes as you move. Examples:

- `Crouching, sneaking | Health 100/100 (unhurt) | Blackjack` — you are low and slow. Good.
- `Standing, running | Health 100/100 (unhurt) | Sword` — you are loud. Less good.
- `Crouching, still (no headroom) | Health 100/100 (unhurt) | Hands empty` — something is above your head. You cannot stand up here.
- `Standing, still | Health 66/100 (bruised) | Bow: Broadhead x20` — you took a hit. The words are unhurt, bruised, wounded and badly hurt.

**Pictures without the HUD.** To take clean pictures of the game, start it with `--no-hud`:
run `./rust_and_robbery --no-hud`. The FPS counter, the dot in the centre, the light gem, the subtitles, the status line,
the lesson line, the objectives list, notices, prompts and the journal note stay hidden for the whole run. The game rules
do not change. Menus, the briefing and the pause, journal and map pages still show. You can see it worked when the
level shows no text at all. `--no-hud` also works with `--screenshot`, `--record` and `--offscreen`, but not with
`--headless`, which draws nothing.

**Prompts.** Each tutorial step has a short hint that names your real key.
For example, the sprint hint is "Hold {key} while you walk to sprint. Fast, but loud.", with your sprint key in place of `{key}`.
If you change a binding, the hint shows the new key.

## 5. Light and shadow

Guards see you when you are lit, close and moving. They see little of you in the dark.

![The moon and the stars over the practice yard](screenshots/moon-sky.png)

### The light gem

- **Dull slate grey:** you are in the dark. Guards struggle to see you.
- **Warm amber:** you are lit. Assume you are seen.
- The colour changes smoothly between the two. Watch it while you move from shadow to light.

### What makes you visible

Your visibility is the light on you, multiplied by your stance, your movement and your clothing.

| Factor | More visible | Less visible |
|---|---|---|
| Stance | Standing (×1.0) | Crouched (×0.6) |
| Movement | Running (×1.35), walking (×1.0) | Standing still (×0.75) |
| Light on you | Next to a torch or brazier, or with a fire arrow on the string or burning near you (+0.12) | Out of every light's reach |
| Foliage | Out in the open (×1.0) | Inside a bush or loose hedge: standing (×0.6), crouched (×0.25) |

### Hiding in bushes

Bushes grow in the practice yard, in the Fuchs garden and on the Salt Quay; the Fuchs garden also has a loose hedge.
Clipped hedges are walls. Shaggy bushes and loose hedges let you in.
A clipped hedge is a dark box with flat sides and straight edges, like the ones along the Fuchs garden walls.
A loose hedge is lighter, ragged, and has notches in its top you can see through.

1. Walk into a bush until your feet are inside its leaves.
2. Hold **C** to crouch.
3. Stand still. Your light gem turns greyer: a crouched thief in a bush is a quarter as visible as one in the open.
   Standing up in a bush still hides part of you (×0.6), but your head and the bush look equally suspicious.
4. Wait until the guard walks on. Then crouch-walk out on the far side.

Guards can still see into a bush. They are not blind, only short of evidence.
Leaves rustle when you move through them (see [section 6](#6-sound-and-surfaces)). Standing still in a bush is silent.

Trees are not bushes. A trunk blocks you and a guard's view like a pillar, so you can hide behind one.
The leaves high up block nothing. Nobody has ever escaped a guard by climbing into a crown of leaves, except in
songs, and the songs are wrong.

### Lights in the world

| Light | Reach |
|---|---|
| Candle | about 3 m |
| Torch | 7 m |
| Brazier | 9 m |
| Moon | Everywhere, but faint, and only where nothing blocks the sky |

Light fades smoothly towards the edge of its reach. Walls and big boxes block light.

### Making it darker

1. Walk up to a candle.
2. Press **F** to pinch it out.
3. The flame goes out and the area gets darker. Your gem turns greyer.

A **water arrow** puts out flames where it lands: candles, torches and braziers.
It does not put out the moon. In the words of the rule book: "The moon is famously waterproof."

## 6. Sound and surfaces

Guards hear you. Every step makes a sound. How loud it is depends on three things:

1. **The floor.** See the table below.
2. **How you move.** Standing still makes no step sound. Walking is normal (×1.0). Running is loud (×1.8).
3. **Your stance.** Crouching halves the sound (×0.5).

| Floor | Loudness | Advice |
|---|---|---|
| Carpet | 0.15 | Walk on it. Thank the owner silently. |
| Grass | 0.2 | Quiet and forgiving. |
| Earth | 0.22 | Packed soil. Nearly as kind as grass. |
| Straw | 0.3 | Rustles. The stable cat will judge you. |
| Wood | 0.45 | About one board in three creaks: a small extra noise. Crouch. |
| Stone, cobbles | 0.6 | Heel and toe go clack-clack, and the hall echoes. Crouch and walk. |
| Gravel | 0.75 | Crunchy. Every step is a confession. |

Other sounds guards can hear:

| Sound | Loudness |
|---|---|
| A door | 0.5 |
| An arrow hitting something (broadhead, fire, poison) | 0.7 |
| A blunt arrow landing | 1.1 |
| A thrown object landing | 0.8 |
| A body dropped on the floor, or a guard collapsing | About 1.3 on boards, 1.5 on stone, 0.45 on a rug |
| Anything else that falls | Louder when it is heavier, falls faster or hits a harder floor |
| Steel on steel: a guard parries your cut, or your block stops his blow | 1.2 |
| A shout | 2.0 |
| You landing from a jump | Louder the faster you land |
| You moving through a bush or loose hedge | 0.375 a step, like a crouched step on gravel; 0.675 when running |

A water arrow only hisses. Guards do not hear it.

Sound gets weaker with distance. At 4 m a guard hears half of it. A wall in between leaves about a third.

You hear the guards too. Their boots are louder than your soft shoes, and you hear each step on stone from about 15 m away. In a fight you hear a guard grunt as he winds up and his weapon whoosh as he strikes, and a thud when it hits you. Put a carried body down on a rug or on grass when you can.

### The harp

A harp plays in the main menu and at the briefing. It fades out within 2 seconds when a job starts.
In a job it plays now and then: a few quiet bars, then a long silence. It is much quieter than a guard's steps nearby.

- The harp stops while a guard or a dog has noticed something. It comes back after 20 seconds of calm. The time in a pause does not count.
- Guards never hear the harp.
- To play without music, start the game with `--no-music`: run `./rust_and_robbery --no-music`. The menu is then silent until you move the highlight.

### Peg legs

A guard with a peg leg sounds different. On wood, stone and cobbles every other step is a wooden "tock": a quick tock and step, then a longer pause. On other floors you hear a normal step. See [Peg-legged guards](#peg-legged-guards).

## 7. Guards and their moods

Guards are not psychic. They only know what they see and hear.
Each guard has a mood. You can see it in how they act and hear it in what they say.

Purpose of the diagram: show the guard moods and what moves a guard from one to the next.

```mermaid
flowchart LR
    routine([Routine])
    suspicious[Suspicious]
    investigating[Investigating]
    alerted[Alerted]
    pursuit[Pursuit]
    searching[Searching]
    guarded[Guarded]
    routine -->|hears or glimpses something| suspicious
    routine -->|clear stimulus| investigating
    suspicious -->|it keeps happening| investigating
    suspicious -->|calms down| routine
    investigating -->|looked for a while, found nothing| routine
    routine -->|sees you clearly, or hears an alarm call| alerted
    suspicious -->|sees you clearly| alerted
    investigating -->|sees you clearly, or finds a body| alerted
    alerted -->|can see you| pursuit
    alerted -->|knows where you were| searching
    alerted -->|no clue at all| guarded
    pursuit -->|loses sight of you| searching
    searching -->|sees you again| pursuit
    searching -->|search time is up| guarded
    guarded -->|15 seconds pass| routine
    classDef calm fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef wary fill:#8A7346,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    classDef danger fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:3px
    classDef cooling fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class routine calm
    class suspicious,investigating wary
    class alerted,pursuit danger
    class searching,guarded cooling
    linkStyle default stroke:#77736B,stroke-width:2px
```

| Mood | What the guard does | What you hear, for example |
|---|---|---|
| Routine | Walks the patrol and waits at each point. | "Back to the rounds. The glorious, endless rounds." |
| Suspicious | Stops and looks around. | "Probably rats. Big rats. Rats with boots." |
| Investigating | Walks to where the noise or glimpse was. | "Whoever's there, I'm armed. Mostly with opinions." |
| Alerted | Raises the alarm. Nearby guards hear the call. | "Intruder! Everyone panic in an orderly fashion!" |
| Pursuit | Runs at you. Within 2 m he fights you with the weapon he carries: see [Guards fight back](#guards-fight-back). A guard without a weapon, or one who cannot reach you, keeps away. | "There you are! Stop being there!" |
| Searching | Checks where you were last seen, then a few spots nearby. | "Where'd they go? Where does anyone go?" |
| Guarded | Stays watchful for a while, then goes back to work. | "Must've been the wind. The wind that wears boots." |

### Guards fight back

A guard who hunts you draws his weapon. When he is back on his round, he puts it away again.

| Who | Weapon | One hit costs you | From full health |
|---|---|---|---|
| Sentries and patrols in the jobs | Sword | 50 health | Two hits drop you |
| Gerald in the practice yard | Wooden practice sword | 34 health | Three hits drop you |
| Servants and sleepers | None | Nothing | They never strike |

Every blow goes the same way:

1. **He walks up.** Once you are in his reach, he stops about 1 m from you. His reach is 1.25 m on level ground, and
   1.6 m when your feet are 0.3 to 1.6 m higher or lower than his.
2. **He waits** 0.4 to 0.8 seconds. If you hold a drawn bow within 4 m of him, he does not wait, and he runs at you.
3. **Wind-up, 0.6 seconds.** His weapon goes back, and you hear a grunt. This is your warning.
4. **Strike, 0.15 seconds.** You hear a whoosh. At its end the blow hits you if you are in his reach, within 60° to
   either side of where he faces, with nothing in between. A hit lands with a thud.
5. **Recovery, 0.8 seconds.** His weapon is low, and he stands still. Then he waits again, and the next blow starts.

- If you back away, he follows, faster than you back off, up to his run of 3.8 m/s. In his wind-up and his strike he
  only steps after you at a walk, and he turns slowly: 1.5 radians (about 86°) a second. Run round him while he winds
  up, and his blow goes where you were.
- In a fight he keeps track of you for 2 seconds after he last saw you, as long as you stay within 2.5 m. Beyond
  2.5 m he runs after you again.
- One or two guards strike one at a time. From three guards on, two can strike at once, the second at least
  0.3 seconds after the first.
- Two or more guards spread round you, about 1 m away: two on opposite sides, three a third of a circle apart. In a
  corridor or a doorway, where they cannot walk round you, they strike from the front.
- A guard who sees a fight joins it.
- Each guard raises the alarm once per hunt, and each wound makes him shout again. A guard who came at a colleague's
  call calls for help himself when he first stops in front of you.
- A guard who fights you is braced: the blackjack does not knock him out, from any side.

#### How to beat a guard

From the front, a guard parries your sword while he walks up, waits or winds up. Steel rings on steel, and a guard in
the next room hears it. Arrows are never parried.

He is open:

- in his strike, in his recovery, and while an arrow staggers him;
- from the side and from behind, at any time.

So:

1. **Step back in his wind-up.** When you hear the grunt, step back out of his reach. The blow misses.
2. **Cut in his recovery.** The cut wounds him and staggers him: he slides 0.5 m back for a quarter of a second.
3. Or **come from the side.** His parry works only from the front.
4. Or **block** his blow with the sword. See [Blocking](#blocking).

You know it worked when your cut makes him stagger back instead of ringing off his blade.

More rules:

- A wound in his wind-up or his strike does not stop his blow. He staggers after it lands.
- A wound while he walks up or waits makes him flinch: he stands still for a quarter of a second.
- One wound per blow. After your cut wounds him, he parries every further cut, from any side, until he strikes again.
  After a wound in his wind-up, the strike of that same blow does not count: he parries until the strike after it.
- The stagger that your own cut caused does not open him: a cut into it is parried. Only the stagger after an arrow
  leaves him open.

#### Guards who cannot reach you

On a ledge or a top, on a ladder or a rope, or on stairs more than 1.6 m above his feet, a guard cannot strike you.
Then:

1. An armed guard stands and watches you for 1 second.
2. He calls for help, if he has not shouted yet in this hunt. He backs off out of your sight, walking 10 m at most, and
   waits.
3. After 2 seconds without seeing you, he searches round the place where he waited.
4. 20 seconds after he first backed off, he gives up and goes back to his round. The harp can come back once he is on
   his round again.
5. After that, seeing you where he cannot reach you starts no new hunt until he has walked his round for 10 seconds
   without seeing you. If he sees you where he can reach you, he hunts you again at once.

Servants and sleepers carry no weapon. When they hunt you, they keep away at once.

### Guards have bodies

- You cannot walk through a guard who stands. You stop when your bodies touch, 0.6 m from his middle to yours. A guard
  who lies on the floor, or whom you carry, does not stop you, and neither does a guard on another floor.
- A jump does not carry you over a guard, and it does not take you out of his reach. While you jump, fall or climb onto
  a ledge, you count at the height where you last stood. On a ladder you count where you hang.
- If you drop onto a guard, or climb down a ladder onto one, you land beside him: on the side you came from if there
  is room, else at the nearest free spot.
- A guard who walks into you feels you, even in the dark, unless a wall stands between you.
- Guards walk through open doorways, even narrow ones 1 m wide. A locked door stops them until you open it.

### How guards look

Every guard has a face, fitted hair, a shaped body and clothes that hang from it. Watch how a guard moves: it tells you
the mood.

- **Bored.** A guard on routine breathes, shifts the weight from foot to foot and now and then glances to the side.
  A guard who only glances now and then is calm. A guard who sweeps the head from side to side is watchful.
- **Alert.** The glancing stops. The head turns to the noise or to you.
- **Knocked out, or carried by you.** No idle life at all.

### Peg-legged guards

Some guards in the missions walk on a wooden peg leg. About one guard in four has one, and every mission has at least one who walks a route. Gerald in the practice yard has two good legs.

- **Slower.** A peg-legged guard walks and runs 15 % slower than the others. Your head start lasts longer.
- **Limp.** The guard hurries over the peg and rests longer on the good leg.
- **Tock.** On wood, stone and cobbles you hear a wooden "tock" on every other step. You know who is coming before you see them.

You can check it: stand still in a dark spot near a stone floor and listen. A tock, a step, a pause: that is the peg leg.

### How suspicion works

- Suspicion grows while a guard sees or hears you. It shrinks only while the guard notices nothing.
- **Noise alone never proves you are there.** A noise can make a guard investigate, but only sight makes a guard certain.
- A guard sees up to 18 m, in a cone of 110° to the front. Nothing behind.
- An alarm call carries about 15 m. Guards further away keep their calm.
- A guard who finds a knocked-out or dead colleague becomes Alerted at once. "Man down! Well, man lying down. Same thing."
- A guard who sees you carry a body raises the alarm once. Then the guard runs after you, even while you keep walking with the body.
- A sleeping guard sees only 1 m. A noise that the guard notices wakes the guard, who then sees as far as every other guard.
- A sentry stands at a post: Gustav at the mansion gate, Matthias on the warehouse roof. A lure that a sentry hears in the open sends the sentry over to look: a blunt arrow that lands, a thrown or dropped thing, or a door. The sentry walks at most 8 m from the post, looks around for 4 seconds and walks back. A noise from beyond a wall or from another floor is no lure: the sentry takes it like any other noise. An arrow that strikes a wall counts on the floor beside that wall. On the way back, a second lure far away only turns the sentry. A noise while the sentry still looks around draws the look there, but never more than 8 m from the post.

### How to recover

1. **Break line of sight.** Get behind a wall or into the dark.
2. **Stop making noise.** Crouch and stand still on a quiet floor.
3. **Wait.**
   - A Suspicious guard calms down and goes back to Routine.
   - An Investigating guard looks around the spot for 4 seconds, then gives up. The guard gives up after 25 seconds at most.
   - A Searching guard checks 4 spots, and gives up after 25 seconds at most.
   - A Guarded guard returns to Routine after 15 seconds.
4. You know it worked when you hear something like "Well, I looked. That counts as looking."

## 8. Tools

There are three pieces of equipment, one per number key. Keys 4 to 8 choose the arrow kind.

- **In the practice yard** you start with the blackjack and the sword. The bow and a quiver lie in the yard, because the yard teaches the bow.
- **On every job** you start with all three and a full quiver: 20 broadhead, 20 water and 20 blunt arrows. There are no fire or poison arrows, no food and no meat at the start.

Your hands start empty. Press a number key to take a tool in hand.

| Slot | Tool | Use | Description |
|---|---|---|---|
| 1 | Blackjack | Strike from behind. The guard takes a nap. An alerted guard who faces where he last saw trouble sees it coming, and a guard who fights you is braced for it from every side. | "A leather sap full of sand. For people who need a nap and don't know it yet." |
| 2 | Sword | Melee attack. Kills a guard who has not noticed you; one who has is wounded and needs more blows. Hold the right mouse button to block. Fighting several guards is a bad idea. | "A sword. Fine for duels, terrible for a career in quiet burglary." |
| 3 | Bow | Hold the primary button to draw, release to shoot, right mouse button to cancel. | "A yew bow. Points arrows at problems. Occasionally at the right ones." |

![The sword in hand](screenshots/sword.png)

### The sword and the blackjack

You see your own hands on the grip, in worn leather gloves.

- Click the **left mouse button** to strike. The blow lands a moment after the click, where you see the weapon meet
  the target. A sword cut sweeps across the view and hits a guard when the blade passes him: 0.12 to 0.27 seconds
  after a quick click, about 0.2 seconds for a guard straight ahead. The blackjack lands 0.23 seconds after the click.
  Whether the guard is in reach, and whether you stand behind him, counts at that moment, not at the click.
- At rest the sword hangs low on the right with its point forward, so the middle of the view stays free.
- The sword cuts diagonally: from high on the right down to the low left, then back up the same line, and so on. The
  fast part of a cut leaves a thin, faint streak behind the point.
- Hold the button down: the sword waits wound up and cuts when you let go. Hold it for 0.3 seconds and it thrusts
  with the point instead. A thrust lands about half a second after the press. It wounds like a cut, and mail does not
  turn it.
- The blackjack goes up over your shoulder and comes down. From the front the guard sees it coming while it goes up:
  the blow only startles him, and he comes looking for you.
- The next blow can start 0.55 seconds after the last one began. A click before then is lost. If the last blow is
  still coming back, the new one starts from where the weapon is.
- When a blow lands on a guard or the straw dummy, the weapon in your hand stops for a moment (65 milliseconds). The
  world does not stop, and the next blow is not delayed. A miss, or a blow that hits a wall, does not stop.
- Switch weapons during a blow and the blow is lost. In the pause menu the blow waits.

How far a blow reaches:

| Blow | Reach on level ground | Arc |
|---|---|---|
| Sword cut | 1.6 m | 50° to each side |
| Sword thrust | 1.75 m | 15° to each side |
| Blackjack | 1.5 m | 30° to each side |

- The reach counts along the ground, from your middle to the guard's. With your feet 0.3 to 1.6 m higher or lower
  than his, a cut and a thrust reach 1.6 m and the blackjack 1.5 m. Further apart, no blow reaches.
- A guard counts when any part of his body is in the arc. Close in, that widens the arc by up to 30°.
- One blow hits one guard: the first one the cut meets. A thrust or a blackjack takes a guard whose middle is in its
  arc before a nearer one who only reaches over its edge. A guard in front shields the one behind him.
- A blow does not go through a wall or a shut door. It passes over a guard who lies on the floor, a body you carry,
  and cats and dogs. A sleeper in bed can be hit. The straw dummy is hit only when no guard is in reach.
- A sword that hits a guard rings out. A guard who lives through a sword blow jolts back for a quarter of a second.
  In a fight a cut can also root him or throw him back: see [How to beat a guard](#how-to-beat-a-guard).
- Each sword cut costs stamina. See [Stamina](#stamina).
- When a blow has a target in its arc and reach, your view steps forward with it and back again: about half a metre
  with the blackjack, less with the sword. It never steps into a wall or a door, and a blow into the air does not step
  the view forward. Only the view moves: the reach still counts from where you stand.

You know it worked when the straw dummy in the yard wobbles a moment after your click.

A fight at the mansion gate: Gustav sees the thief coming and stares. The first cut, from the right, lands before he
fights; his mail turns part of it. From then on he fights. The second cut, from the left, rings off his blade: he
parries it from the front as he comes on. The thief steps back from his first blow, which misses, and cuts from the
right into his recovery: Gustav staggers back. He comes on again, the thief steps back from his second blow, and the
fourth cut, from the left in that recovery, fells him. The [clip](media/duel.gif) shows the whole fight.

![At the mansion gate, between its two burning torches, a sword cut from the right meets Gustav, and he jolts back](screenshots/play-duel.png)

#### Who dies from one blow

A guard is **unaware** when he is not hunting you and does not see you. A guard hunts you when he is Alerted, in Pursuit
or Searching. "Sees you" counts even a faint sight: a guard who faces you in the dark, with nothing in between, can see
you a little.

- One sword blow kills an unaware guard.
- A guard who sees you, and a guard who hunts you, is only wounded by a blow from the front. A guard who fights you
  may parry it: see [How to beat a guard](#how-to-beat-a-guard).
- A blade in the back kills a guard who is not hunting you, even one who has just walked into you.
- A guard who hunts you takes wounds from every side, from behind too.
- A sleeper dies from a blade from any side, unless he has just bumped into you. A sleeper who has woken is a guard like
  any other.

#### Wounds

A wounded guard falls when his wounds reach 6 points:

| Hit | Points | Hits to fell him |
|---|---|---|
| Sword cut, guard without mail | 3 | 2 |
| Sword cut, guard in mail | 2 | 3 |
| Sword thrust | 3 | 2 |
| Broadhead or fire arrow in the body | 2 | 3 |
| Broadhead or fire arrow in the head | — | 1 |

Sentries and patrols wear mail. Servants, sleepers and Gerald in the yard do not. A wounded guard moves at three quarters
of his speed. A guard who is cut by a sword and lives complains about it, in lines of his own. A guard who lives through
an arrow jolts back for a quarter of a second, as from a sword, and turns to where it came from.

A broadhead or fire arrow needs three quarters of a full draw (0.45 seconds) to wound or kill a guard who sees you or
hunts you. Loosed sooner, it glances off: he is startled and takes no points. A guard who has not noticed you is hit
at any draw. Whether a shot hits the head or the body depends on the guard: a short guard's head sits lower.

You know a guard is wounded when he shouts, hunts you and is slower than before.

### Blocking

1. Press **2** for the sword.
2. When a guard in front of you winds up (you hear the grunt), hold the **right mouse button**. The sword comes up
   across the top of your view.
3. Hold it until his blow lands.

You know it worked when you hear a clang, the blade jolts in your hands and your health stays the same.

- Raise it in his wind-up. It must be up before his strike begins. Raised at the start of the strike or later, it is
  too late.
- It stops blows from the front only: within 60° to either side of where you look.
- It needs at least 25 % stamina to rise (full stamina is 100 %, see [Stamina](#stamina)). With less, the game says
  "Your arm says no."
- Each blocked blow costs 25 % stamina. The clang is loud: a guard in the next room hears it.
- While it is up, it costs 5 % stamina a second, and no stamina comes back.
- A blow that meets the block when you have less than 25 % stamina left breaks it. Half the blow gets
  through (25 health from a sword, 17 from Gerald's practice sword), your stamina drops to nothing, and the block stays
  down until you press the button again.
- With the block up you walk at half speed, and you cannot run or cut. If you press it during your own cut, the block
  rises when the cut ends.
- With the bow in hand, the button eases the draw. With the blackjack it does nothing, and the game says "A blackjack
  parries nothing. It knows its place." With empty hands it does nothing.
- From full stamina, a block held up all the time against one guard stops two blows; the third breaks it. Let go
  between his blows.

#### Stamina

Stamina is what your arms have left. Full stamina is 100 %. It is not shown on the screen; the lines below tell you
when it runs out.

- Each sword cut costs 15 %. With less, no cut starts, and the game says "Your arm files a complaint." No cut starts
  while the block is up.
- A blocked blow costs 25 %. A raised block costs 5 % a second.
- Stamina comes back at a quarter of your stamina limit per second: 25 % a second when you are healthy (see the injury
  table in [Food and health](#food-and-health)). It does not come back during a cut, while the block is up, or for
  1.5 seconds after a blocked or broken blow. Lower the block, and it comes back at once, unless a blow met the block
  in the last 1.5 seconds.
- These rules hold with the sword, the blackjack or empty hands. With the bow in hand, the bow keeps its own
  count of stamina.

### The bow

1. Press **3**. The bow is in your hands.
2. Hold the **left mouse button**. The string draws back to your cheek, and the limbs bend and creak. Full draw takes
   0.6 seconds.
3. Aim with the small dot in the middle of the screen. At full draw the arrow on the string points where the shot
   goes, and the drawn bow leaves the dot free. An arrow falls a little on its way, so aim a touch higher at a far
   target.
4. Release the button. The arrow flies with a twang and a whoosh, and the bow jumps in your hand. The next arrow is on
   the string 0.35 seconds later. Until then the bow does not draw: hold the button and the draw starts when the arrow
   is on.
5. To stop without shooting, press the **right mouse button**. The string eases back.

While the bow draws or is held drawn, and for the 0.35 seconds after a shot while the next arrow goes on, you move at
a crouching pace at most: 1.6 m/s, forwards, backwards and sideways, and on a ladder too. Shift does not make you run
then: you walk, as loud and as easy to see as a walker. If wounds or a body on your shoulder already slow you, you stay
that slow. You know it worked when the bottom of the screen says `walking`, not `running`, while you hold Shift with
the bow drawn. So you cannot back away from a wounded guard and shoot him as he comes: he is faster.

The string does not draw while you are in the air or pull yourself onto a ledge. Keep the button held, and the draw
starts once you stand again or hold a ladder. A draw you began on the ground goes on when you jump or walk off an edge.

Hold a full draw for more than 3 seconds and your arms tire. The bow groans, the aim starts to sway and your hands
tremble, and it gets worse every second.
Release too early (less than a fifth of a draw) and the string slaps without a shot. The arrow stays on the string.

### Arrows

The quiver holds up to 20 arrows of each kind. Broadhead and blunt arrows you shoot can be taken back (see [Arrows you shot](#arrows-you-shot)); water, fire and poison arrows are used up. A job starts with 20 broadhead, 20 water and 20 blunt arrows; the yard starts with none.

| Arrow | What it does | Description |
|---|---|---|
| Broadhead | A hit in the head kills a guard who has not noticed you, and any other guard from three quarters of a draw. A hit in the body wounds him; the third one fells him. | "A broadhead arrow. Solves problems permanently. Mind the mess." |
| Water | Puts out flames where it lands. Startles a guard it hits. | "Water arrow. Puts out torches, candles and the ambitions of fire." |
| Fire | Two bundles lie in the guild warehouse: 3 arrows on the quay by the chandlery's wall, 4 on the roof. You carry up to 20 of a kind; arrows that do not fit are lost. By the rules it wounds like a broadhead and sets nothing else alight. It burns on the string, in flight and for 8 seconds after it sticks or comes to lie, and its light shows you. Then it is used up. | "Fire arrow. A torch with delusions of flight. Handle with regret." |
| Blunt | Knocks out a guard who is not hunting you. Only startles one who is. Also a distraction. | "Blunt arrow. Says 'excuse me' at ninety paces. Very firmly." |
| Poison | Not in the game yet: no level has one. By the rules the guard is alerted at once and dies after 5 seconds. | "Poison arrow. Slow, unkind and frowned upon by everyone." |

To choose a kind, press its number key: **4** broadhead, **5** water, **6** fire, **7** blunt, **8** poison. The key
also takes the bow in hand. The mouse wheel steps through the kinds you carry. A kind you have none of cannot be chosen;
a short note says so. Choosing another kind while you draw eases the string first. You know it worked when the bottom
of the screen shows the bow and the kind, for example `Bow: Water x20`. The Controls page of the menu lists these
keys too.

A fire arrow on the string burns: its tip glows, embers rise from it and it lights you a little. That light counts
against you: the light on you rises by 0.12 on a scale of 0 to 1, about a third of a candle. Put the bow away or
choose another kind to hide again.

A fire arrow you shoot keeps burning in flight and for 8 seconds after it sticks or comes to lie. Its light travels with
it and lights anyone near it, you too: within 2 m of a burning arrow you are easier to see, by up to 0.12 right beside it.
A water arrow that lands within 1 m of a burning arrow puts it out at once.

### Arrows you shot

A broadhead or a blunt arrow stays where it comes to rest. You can take it back.

- A broadhead sticks in wood, carpet, earth, grass, straw, leaves and cloth, and in the oak panelling of a wall.
- On stone, plaster, cobbles, gravel, clay, glass, lead and metal it does not stick. It drops at once to the floor
  below where it hit, and lies flat along the wall. One in four of these breaks with a dry snap and a few splinters. A
  broken arrow is gone.
- An arrow that meets a railing or a banister drops at its foot, whole. One that flies over the edge of the level and
  finds nothing below is gone.
- A blunt arrow never sticks. It drops from everything. From a guard it drops at his feet.
- A quick shot that glances off a guard also lies at his feet. Neither of these breaks.
- A broadhead that wounds or kills a guard stays in him. It walks with him and falls with him. If he falls onto it, it
  slips out and lies on the floor beside him.
- A door that opens and a chest lid that lifts drop the arrows in them to the floor beside them.
- Water and poison arrows are used up where they hit. A fire arrow is used up when it has burnt out or is put out, and at
  once when it hits a guard. A fire arrow never breaks.
- At most 60 shot arrows stay in a job. The 61st takes away the oldest.
- The arrows that stay are saved with the game, also those in guards. A new job starts without them.

To take an arrow back:

1. Walk up to it. You reach as far as for any other thing.
2. Put the dot on the arrow itself. The prompt says "Take the arrow", or "Take the blunt arrow".
3. Press **F**. The arrow goes into the quiver and makes no noise that guards hear.

You know it worked when the note says `Took 1 broadhead arrow` (or `Took 1 blunt arrow`) and the count at the bottom of
the screen goes up by one.
With 20 of that kind the arrow stays where it is, and the note says `No room: you carry 20 broadhead arrows already`.

- The dot must be on the arrow. Aim beside it, and the door, chest or body it sits in is used instead.
- An arrow in a guard who stands stays his. Once he is knocked out or dead, take his arrows one by one, or pick him up:
  that pulls out every arrow that fits into the quiver, and the rest drop beside him. The note says, for example,
  `Pulled 3 arrows out of Gerald`.

### Food and health

You have 100 health points. Food heals a little, never more than its amount, and never above full health.
You carry up to 5 portions of each food.

| Food | Heals | Description |
|---|---|---|
| Apple | 5 | "An apple. Keeps the physician away, but not the guards." |
| Bread | 10 | "Day-old bread. Possibly week-old. Still technically food." |
| Cheese | 12 | "A wedge of cheese. Smells like a cellar. Tastes like victory." |
| Roast chicken | 18 | "Half a roast chicken. The other half was evidence." |

Injuries slow you down:

| Health | State | Speed | Aim sway | Stamina limit |
|---|---|---|---|---|
| 80 to 100 | Healthy | 100% | normal | 100% |
| 55 to 79 | Bruised | 95% | ×1.1 | 90% |
| 30 to 54 | Wounded | 80% | ×1.4 | 70% |
| below 30 | Severely wounded | 60% | ×1.9 | 45% |

- A body on your shoulder slows you to 60% as well. Both count: severely wounded and carrying a body, you move at 36% of your normal speed. Put the body down to be faster.
- Stand still to recover: 1 health every 2 seconds. Standing or crouched both count. Any step, a jump, a climb or a hit starts the count again. Nothing heals while the game is paused. Watch the health on the status line rise.
- Food does not cure a severe wound. You stay severely wounded until the mission ends.
- Falling hurts when you land faster than 7 m/s. Roughly: do not jump off roofs.
- Every new mission starts at full health.
- When health reaches zero, the attempt fails. The game tells you why, for example "Gravity remains undefeated."

### Loot, keys and mission items

- **Loot** has a value in crowns. Missions ask for a loot total.
- **Keys** open locked doors and chests. "Opens a door. Which door? That's the fun part." A locked door opens as soon
  as you take its key, wherever you are, without a sound; the notice says "The key turns. The door gives." From then on
  guards can walk through it too.
- **Mission items** are what the job is about. "Important. Do not sell, lose, or eat."
- The prompt names the thing and its value, for example `F: Take Benedikt's lucky spoon - 5 crowns`. The item you look at glints softly. Valuable loot twinkles now and then, but only where light falls on it.
- Your hand does not go through walls. When a wall or a closed door stands between your eyes and a thing, you see no prompt. Open the door or walk around the wall.
- When you have no room for a thing, it stays where it is. The notice tells you why, for example `No room: you cannot carry more than 3`. Use up some of what you carry, then press F again.

### Treasure chests

Every level has at least one chest. Look at it and use F.

- **Tap F** (let go at once): the lid swings up in under a second and creaks loudly. A guard within about 10 m hears it.
- **Hold F** for a moment: the lid eases up over two seconds and makes no sound. Once it moves slowly, you can let go.
- **Locked chests** need their key from the same level. Without it you only rattle the padlock. With it, the lock opens and the lid starts to move.
- **Taking:** the first F on an open chest takes the top item, the second F takes everything else. Look straight at one item to take only that one.
- An empty chest tells you: "Someone got here first. Possibly you."
- Chests stay as you left them when you save and load.

You can see it worked: the lid is up and the notice line names what you took. Details: [the chest design](design/chests.md).

| Closed | Open |
|---|---|
| ![Benedikt's chest, closed](screenshots/chest-closed.png) | ![Benedikt's chest, open, with bread and coins](screenshots/chest-open.png) |

![Fuchs's strongbox in the study, open, with the ring and the purse](screenshots/chest-strongbox.png)

### Doors without a key

Some doors in the Merchant's Mansion have no lock at all. They are latched, barred or bolted instead. Look at one and the prompt tells you which:

- `F: Open the kitchen door (on the latch)`: it opens from either side. "Left on the latch for the cat. The cat will get the blame."
- `F: Open the front gate (it groans)`: it opens from either side, and Gustav hears it.
- `F: Open the front door (barred from the inside)` and `F: Open the garden doors (bolted from the inside)`: from outside you only learn that you are on the wrong side. From inside, F lifts the bar or draws the bolts, and you can leave that way.

Opening one makes the noise of a door, so a guard nearby comes to look. An opened door stays open, and guards may walk through it too. A quicksave keeps it open; a restart shuts it again.

You can see it worked: the door is gone from the doorway and the notice line says what you did.

## 9. Map and journal

### Map

1. Press **M**. The map opens.
2. Press **M** again. The map closes.

### Journal

The journal tells you what to do now, how to do it, and what you have already done.

1. Press **J**. The journal opens on a parchment card over the game.
   The game stops behind it: guards, arrows and the mission clock all wait.
2. Read the card:
   - **Now**: the task to do now. In the tutorial this is the current lesson.
   - **Hint**: how to do it. The hint names your own keys. If you change a key, the hint shows the new one.
   - **Lessons, in order** (tutorial only), **The job** (the required tasks) and **Extra credit** (the optional tasks).
   - **Loot**: the crowns you carry and the crowns the job asks for.
   - A quill tick marks a finished entry. A pointing hand (☞) marks the task to do now. A dot marks an entry that is still open.
3. Press **J** or **Esc**. The card closes and the game goes on.

![The journal over the practice yard](screenshots/journal.png)

You can also open the journal from the pause menu: choose **Journal**.

When a lesson or a task is ticked off, `Journal updated (J)` shows near the top of the screen for three seconds.
It has its own line, so the notice about what you picked up stays readable.

Press **Tab** to see the lessons (in the tutorial) and the tasks at a glance in a small panel. The game goes on while it shows. Press **Tab** again to hide it.

## 10. Saving and loading

1. Press **F5** to quicksave.
2. Press **F9** to load the quicksave.

A save holds your position and view, your health, your stamina and your block, your inventory and stance, every guard (in the middle of a blow too), which lights are on, which items you took, which latched, barred or bolted doors you opened, every treasure chest (open, shut, locked and what is still inside), every cat and dog with its mood, the meat on the floor, the broadhead and blunt arrows you shot that stay, which animal notes you have seen, the mission state, the tutorial progress and the time. A load never makes an animal hiss or bark by itself. It makes no landing sound when you saved on the ground; when you saved in the air, you fall and land as usual. A treasure chest that you saved in the first moment of holding the key is shut after the load.

If the explored map in a save does not fit the level, the game starts with an unexplored map. Everything else in the save loads.

The save file is plain JSON text with a version number (version 6). Saves of versions 1 to 5 from older game versions are converted when they load. A version 3 save has no animals in it: the animals start where the level puts them. In a save of version 4 or older, each old wound of a guard becomes 3 points. After a load of a version 5 save or older, no guard is in a fight and your block is down. A version 6 save does not load in 0.10.x: it says `save file version 6 is not supported (expected 5)`.
If the game cannot use a save file, it refuses it and tells you why:

| Message | Meaning | What to do |
|---|---|---|
| `save file is damaged: ...` | The file is not valid JSON. It was cut short or edited. | Load an older save. |
| `save file content is invalid: ...` | The JSON is fine but fields are wrong or missing. | Load an older save. Do not hand-edit saves. |
| `save file version N is not supported (expected 6)` | The save comes from a newer game version, or its version number is unknown. | Use the game version that wrote it. |
| `save file could not be read: ...` | The system refused to read the file, for example because of its permissions. | Check that the save folder can be read. |

Some impossible values in an edited or damaged file are put right instead: health above its maximum or below zero, stamina above what your injury allows, a weapon in hand that you do not carry, a chest lid that is more than open, and a guard on his feet with wounds that would have felled him. You can see it worked when the game loads and shows normal values.

The version is checked first. A save with an unknown or newer version is refused before anything else is read.

A quicksave is loaded back in memory before it is written. If it would not load back as the same game, the game does not write it and shows `Could not save: the save would not load back. Nothing was written.` A quicksave you made before stays on disk as it was; load it with **F9**. You can see the refusal worked when the message shows and F9 brings back that earlier save, not the moment of the refused one. If you had no quicksave yet, F9 still says `No quicksave yet. Press F5 to make one, ideally before the fall.`

### Where your saves are

The game keeps your quicksaves and your campaign progress (`profile.json`) in one save folder. Since 0.7.0 this is the
data folder of your system, so it no longer matters from which folder you start the game:

| System | Save folder |
|---|---|
| Windows | `%APPDATA%\rust_and_robbery\saves`, usually `C:\Users\<name>\AppData\Roaming\rust_and_robbery\saves` |
| Linux and other systems | `$XDG_DATA_HOME/rust_and_robbery/saves`; without `XDG_DATA_HOME`: `~/.local/share/rust_and_robbery/saves` |

The game picks the folder in this order:

1. The folder you give with `--save-dir <folder>`. The game uses it as it is.
2. A folder named `saves` in the folder you start the game from, while the data folder holds no save. Older versions
   saved there, so your old saves still load. The game copies and moves nothing.
3. The data folder of the table. The game makes it at the first save.
4. `saves` in the folder you start the game from, when your system names no data folder (no `APPDATA` on Windows, no
   `XDG_DATA_HOME` and no `HOME` elsewhere), or when the data folder cannot be made. In that case the game says why.

When both folders hold saves, the data folder wins and the old `saves` folder is left alone. The main menu then says
so in one line: which folder the game uses and which one it leaves alone. It names the old folder with its whole path,
for example `/home/anna/saves`, so you can find it also when you start the game from a launcher. A long folder name
is shortened at the front ("..."). Letters that the menu font lacks lose their accent
or show as "?" (`zoë` shows as `zoe`). The line goes away when the old folder holds no saves any more (see **Move old
saves** below).

To see which folder the game uses, start it from a terminal. Before the game starts, it prints a line such as
`rust_and_robbery: save folder /home/anna/.local/share/rust_and_robbery/saves (the platform data folder)`.
In brackets it says why it chose that folder.

**Move old saves.** If you played a version before 0.7.0, your saves are in the `saves` folder next to where you
started the game. You can keep starting the game from that folder; it still finds them. To move them for good:

1. Quit the game.
2. Copy every file of the old `saves` folder (`profile.json` and the `quicksave-*.json` files) into the save folder
   of the table. Make the folder first if it does not exist.
3. Rename or delete the old `saves` folder, so that it no longer counts (rule 2).
4. Start the game. Done when the start-up line names the data folder, the main menu offers **Continue** and shows no
   line about old saves.

## 11. Tutorial walkthrough

Old Benedikt's practice yard has 11 lessons. **They go in order.** The line at the top of the screen always shows the next lesson with its number and the keys for it, for example "Lesson 4 of 11: Jump onto the crates. Press Space to jump onto the crates." When you finish a lesson, the line moves on to the next one, and a short note says "Journal updated (J)".

How to see where you are:

- Press **Tab** for the numbered list of lessons and the yard's tasks. The game goes on while it shows. A tick (`[x]`) marks a lesson that is done, `[>]` the lesson to do now.
- Press **J** for the journal. It stops the game and shows the lesson to do now with a hint, all lessons and the tasks.

Did a lesson early by accident, for example took the bow while still learning to walk? It is ticked at once, and the line names the first lesson that is still open. Two lessons count only in their turn: sneaking past Gerald (7) and the last one (11).

The keys below are the defaults. The game always shows your own keys.

1. **Look around and walk.** Walk with W, A, S, D and look around with the mouse. A few steps will do.
2. **Sprint.** Hold Shift while you walk.
3. **Crouch through the tunnel.** Hold Ctrl to crouch, then walk under the low beam into the tunnel.
4. **Jump onto the crates.** Press Space next to the crates.
5. **Climb the ladder to the rampart.** Walk into the ladder with W and keep walking. At the top, keep walking: you step onto the rampart.
6. **Pinch out the candle.** Stand next to the candle and press F. Watch your light gem go dim.
7. **Sneak past Gerald.** Go down the ladder and get behind the archery butts without being seen. Hold Ctrl to crouch and keep to the dark. If Gerald notices you, Benedikt tells you to climb back to the rampart and try again.
8. **Take the bow.** Walk to the bow and press F.
9. **Hit two straw targets.** Press 3 for the bow, hold the left mouse button to draw, let go to shoot.
10. **Blackjack the dummy from behind.** Press 1 for the blackjack, walk up behind the dummy and click.
11. **Take the lucky spoon and leave by the gate unseen.** The spoon lies in the yard near the gate. Press F to take it, then walk out through the gate while no guard is after you.

Gerald fights with a wooden practice sword: 34 health a hit, so three hits drop you. The first time in a visit that he winds up at you, Benedikt tells you how to block: "Gerald's winding up. Hold Right Mouse to put your sword in his way, before he swings. Not after. After is what bruises are for." If the sword is not in your hand, the line is "Gerald's winding up, and your hands are empty. Press 2 for the sword, then hold Right Mouse to put it in his way before he swings." The line shows your own keys. It is a hint, not a lesson, and it is not saved: after a load it can come once more. Climb out of his reach, for example back to the rampart, and he keeps away and later goes back to his round (see [Guards who cannot reach you](#guards-who-cannot-reach-you)).

The tutorial's tasks match the last lesson: take Benedikt's lucky spoon, and leave through the gate unseen once every lesson is done. The silver goblet on the crates and the coin purse on the rampart are extra credit.

## 12. Missions

Pick a job on the job board: **Missions** in the main menu. Read the briefing and press **Enter** to start.

![The job board with the three jobs](screenshots/job-board.png)

**Free choice of jobs** is on at the start. Then you can take any job in any order, even the warehouse on day one. The row under the notices shows the setting: "Free choice of jobs: on". To switch it, select the row and press **Enter**. The game saves the setting at once, and **New game** keeps it.

The setting only decides which jobs the board lets you start. A job you have finished always counts: it pays, it is ticked off and its best run is kept, even if you switched free choice off while that job was still in a quicksave.

With free choice off, the missions go in the story order below. Each one unlocks when the one before it is complete. A sealed notice says what to finish first.

Purpose of the diagram: show the story order of the missions and what unlocks each one while free choice is off.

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

Both jobs come from **Mother Wrenna**, a fence behind a turnip stall. She calls everyone "dear", owns a lot of cats and judges hats harshly.

### What you start with

You start each job with the bow, the sword, the blackjack and a full quiver: 20 broadhead, 20 water and 20 blunt arrows. Nothing carries over from an earlier job.

1. Press **3**. The bow is in your hands.
2. You know it worked when the status line shows "Bow: Broadhead x20".

A restart gives the starting gear back. A quickload gives you what you carried when you saved.

### How a mission is scored

- **Success:** every required objective is done and the loot target is met.
- **Partial success:** every required objective is done, but the loot is short. The mission still counts as done, so the next one unlocks. Mother Wrenna grumbles.
- **Reward:** loot value, plus 50 crowns per optional objective, plus 100 crowns for all required objectives.
- Knockouts, kills and alarms do not change the pay.
- A replayed mission pays nothing. Money cannot be farmed.

### Mission 1: The Merchant's Mansion

Albrecht Fuchs, cloth merchant, keeps a Silver Reliquary Box in his upstairs study. It holds a saint's toe, allegedly.

![The merchant's mansion at night](screenshots/mansion.png)

| Objective | Kind |
|---|---|
| Steal the Silver Reliquary Box from the upstairs study. | Required |
| Get back to Mother Wrenna's turnip cart. | Required |
| Find the Embarrassing Love Letters hidden in the library. | Optional |
| Leave without anyone raising the alarm. | Optional |

Loot target: 300 crowns. There are three ways in: up the ivy and the walnut tree to the study window, through the kitchen door, or past Gustav at the front gate. The kitchen door and the front gate open with F, but each makes the noise of a door, and the gate groans. "Gustav is distracted by anything, including weather." In truth he leaves his post only for a noise he hears in the open, such as a blunt arrow that lands in the court, and he never goes more than 8 m from it. Inside, Bruno's round takes him into the library for about 10 of every 33 seconds: take the letters while he is in the hall.

### Mission 2: The Guild Warehouse

The Harbour Guild keeps the Harbour Toll Seal in its office above the warehouse on Salt Quay. The level is about height: the roof is the quiet way in.

| Objective | Kind |
|---|---|
| Steal the Harbour Toll Seal from the guild office. | Required |
| Reach the rowing boat at the quay steps. | Required |
| Find the guild's second ledger, the one nobody shows the tax men. | Optional |
| Leave without anyone raising the alarm. | Optional |

Loot target: 250 crowns. Climb the drainpipe to a skylight, or borrow the loading door key from old Ewald while he sleeps. Matthias keeps watch on the roof. A noise on the roof, such as a blunt arrow, draws him over to look, up to 8 m from his post: keep such noises away from the skylight.

The full designs, with maps and routes, are in [Mission design](design/missions.md). It contains spoilers.

The plot of the yard and all five jobs, built and planned, is in [Story](design/story.md). It spoils the ending.

## 13. Animals

Cats and dogs live in the levels. They do not call the guards. They make noise, and the guards hear it like any other noise.

| Level | Animals |
|---|---|
| Tutorial yard | Grimalkin, Benedikt's cat. She roams the yard and has never been caught. |
| The Merchant's Mansion | Duchess the cat and Brutus the dog, both in the garden. The Gardener's Ham Hock lies on the garden bench. |
| The Guild Warehouse | Anchor, Ewald's dog, by the hut on the quay. The Ship's Salt Beef lies on the quay near the start. |

### Cats

- A cat strolls, naps and grooms near its home spot.
- Run near a cat, walk right past it, bump into it or make a sudden noise, and it gets annoyed. First it watches you and meows. Then it hisses. A hiss is quiet: only a guard within about 6 m hears it.
- Annoy it further and it screams and runs home. A scream is loud: a guard within about 15 m hears it, and a guard within about 11 m comes to look. A wall in between shortens both ranges.
- To calm a cat, stand still or crouch near it. Waiting calms it four times faster than walking away.
- A calm cat may walk up and rub your legs. The subtitle under the cat's name says `*rubs against your legs*` and you hear a purr. Do not move. It is an honour.

### Dogs

- A dog patrols near its post. It smells you, even in the dark, within about 8 m, and less well through a wall. It sees you within 12 m when you are in front of it and in the light. It also hears noise.
- A suspicious dog sniffs, then growls (quiet), then barks. A guard within about 13 m hears a bark, and a guard within about 10 m comes to look. The dog barks again every 2 seconds, and each bark makes the guards more suspicious. A dog that keeps you in its senses chases you, barking. It never bites, and it never leaves its post by more than 12 m.
- A dog that finds a knocked-out guard barks at once.

### Meat

1. Pick up a piece of meat with **F**, like any other item. The status line shows `Meat x1`. You can carry 3 pieces.
2. Face where the dog will find it and press **G**. You toss the meat about 3 m ahead. Next to a wall it drops short of the wall. With no meat, G only tells you so.
3. The dog smells meat within about 10 m. It forgets you, runs to the meat and eats it for about 6 seconds.
4. Done when the subtitle shows the dog chewing. After the meal the dog stays friendly for 45 seconds and ignores you.

A piece the dog cannot reach (on a shelf, behind a fence) is not wasted on purpose: after 15 seconds the dog whines and gives up on that piece. Toss another piece closer to the dog: it turns to the nearer one and gives it a fresh 15 seconds.

### First meeting

The first time you see a cat, and the first time you see a dog, Benedikt explains it. Each note shows once while the game runs, in every level. It is kept in your quicksave too: after you load a save made after the note, you do not see it again. A new game shows the notes again. If you quit and start the game again without loading a quicksave, a note can show once more.

## 14. Tips

- **Read the gem before you move, not after.** If it glows amber, you are already a story the guards will tell.
- **Crouch on stone and wood.** Walk on carpet and grass. Never run on gravel.
- **Stand still in the dark.** Standing still makes you less visible and silent.
- **Crouch in a bush, then stay put.** Leaves hide you; leaves you push through tell on you.
- **Put out lights you need to pass.** A dark corridor is a safe corridor.
- **Listen to the barks.** A guard who says "Probably rats" is Suspicious. Wait, and the guard calms down.
- **Noise draws a guard; it cannot convict you.** A blunt arrow against a far wall moves a guard out of your way.
- **Save before a risky move.** F5 is cheaper than a bandage.
- **Do not draw the bow early.** Your arms tire after 3 seconds at full draw, and a drawn bow keeps you at a crouching pace.
- **Take your arrows back.** A broadhead in a wooden door is a broadhead you can shoot again. One on stone may be in pieces.
- **The sword is a last resort.** Two sword blows end you from full health, one once you are down to 50. If you must
  fight, step back when you hear the grunt and cut while he recovers.
- **Feed the dog before it smells you.** Meat thrown early buys 45 quiet seconds. Meat thrown at a barking dog still works, but the guards are already on their way.
- **Never run past a cat.** Walk wide, or stand still and let it get bored of you.

## 15. Troubleshooting

### The window stays black, or the game stops at once

The game draws with the graphics card through Vulkan (Linux) or Direct3D 12 / Vulkan (Windows).

1. Start the game from a terminal. Read the last lines it prints.
2. On Linux, run `vulkaninfo --summary`. You see your graphics card listed.
   If the command fails, install the Vulkan driver for your card (for example the Mesa Vulkan drivers) and try again.
3. Update the graphics driver. Restart the computer.
4. On a machine without a display, the game cannot open a window. For a screenshot only, use `--offscreen`.

If the game prints `rust_and_robbery: unknown argument ...`, a command-line option is misspelled. The next line shows the correct usage.
If it prints `... needs a value`, for example `--screenshot needs a value`, the value after that option is missing. A value cannot start with `--`. For a file with such a name, write `./` in front of it.

### Which build is running?

An old copy of the game can look just like a new one. Check which build you started.

1. In a terminal, run `./rust_and_robbery --version` (Windows: `rust_and_robbery.exe --version`).
   You see one line in the form `Rust & Robbery <version> (<commit>, release)`, and the game does not start.
2. Read the line.
   - `<version>` is the game version, for example `0.11.0`.
   - `<commit>` is the short ID of the commit (the saved state of the source code) the program was built from, seven characters such as `a1b2c3d`.
     `-dirty` after it means the source code had changes that were not committed. Changes to other files, such as the documentation, do not count. `unknown` means it was built without git.
   - `release` is the fast build that releases use. `debug` is a slower build for developers.
3. Compare the version and commit with the [latest release](https://github.com/marcelpetrick/Rust_and_Robbery/releases/latest). If they differ, you run an older build.

The same line is the first line the game prints on every start. It is also in the bottom-right corner of the main menu, at the end of the Credits page and at the top of the About page.

### The game runs slowly

1. Start the game with `--quality low`. Look at the FPS counter in the upper-left corner. `--quality medium`
   gains little over `high` in most places.
2. Close other programs that use the graphics card.
3. To compare the presets on your machine with figures, time each one as in
   [Graphics quality](#graphics-quality).

### No sound

Versions 0.4.0 and 0.5.0 played no sound at all; 0.5.1 fixes it.

1. Check that the system volume is up and the right output device is selected.
2. Start the game after the headphones or speakers are connected.
3. On Linux, the game needs ALSA. With PipeWire or PulseAudio, check that the ALSA bridge is installed.

If you hear steps and doors but no harp, check that you did not start the game with `--no-music`.

### The mouse is stuck, or does not turn the view

- While you play, the game locks and hides the mouse. That is normal.
- Press **Esc** to pause. The mouse is free again. Click in the window to carry on.
- If the view does not turn, click in the window once so it has focus.
- Automated runs (`--frames`, `--screenshot`) never capture the mouse.

## 16. How this manual is made

This manual is a Markdown file in the repository: `docs/user_manual.md`. Change it there.
The controls table must match the defaults in `crates/rr_game/src/input.rs`.

### Screenshots

The game takes its own screenshots. It waits 90 frames for the scene to settle, saves a PNG and quits.

1. Build the release binary: `cargo build --release -p rr_game`. Done when it prints `Finished`.
2. Pick a camera position: feet position `x,y,z` in metres, a turn (yaw) in degrees and, if you like, a pitch in degrees.
3. Run one command per picture. Each uses a fresh save folder, so free choice is on and no job is done yet:

   | Picture | Options after `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --screenshot docs/screenshots/<name>.png` |
   |---|---|
   | `tutorial-yard.png` | `--spawn 0,0,-6,180,5` |
   | `main-menu.png` | `--menu main` |
   | `job-board.png` | `--menu jobs` |
   | `pause-card.png` | `--menu pause` |
   | `about.png` | `--menu about` |
   | `controls.png` | `--menu controls` |
   | `graphics.png` | `--menu graphics` |
   | `journal.png` | `--menu journal` |
   | `sword.png` | `--spawn 0,0,-6,180,5 --equip sword --pose rest` |
   | `moon-sky.png` | `--spawn 0,0,6,45,15` |
   | `mansion.png` | `--mission mansion --spawn -5,0,20,10,8` |
   | `chest-closed.png` | `--spawn -16.4,0,-12.8,0,-35` |
   | `chest-open.png` | `--open-chests --spawn -16.4,0,-13.0,0,-28` |
   | `chest-strongbox.png` | `--mission mansion --open-chests --spawn 10.2,3.5,-5.5,0,-28` |

4. `--offscreen` draws without a window; leave it out to watch. A display or a GPU is still needed.
   `--pose` holds the weapon still at one moment of its movement. `rest`: no movement. `windup`: the end of the
   wind-up (sword 0.12 s, blackjack 0.16 s into the blow). `swing`: the contact pose, where a cut hits a guard straight
   ahead (sword cut 0.195 s, blackjack 0.23 s). `thrust` (sword only): the hit of a thrust, 0.33 s into the blow, not
   counting the hold.
   `cut-right-0` to `cut-right-100` and `cut-left-0` to `cut-left-100` (sword only, in steps of 25): a cut from the right
   or the left held that many per cent of the way through its fast arc, which takes 0.15 s after the 0.12 s wind-up;
   `cut-right-0` is `windup`, `cut-right-50` is `swing`.
   `halfdraw` (bow only): half drawn. `draw` (bow only): fully drawn. The cut also shows the thin streak behind the
   point; in a thrust it is hardly seen, because the point moves along the blade.
   `scripts/e2e_render.sh ./target/release/rust_and_robbery` takes the eight poses below in one go (not the `cut-`
   poses) and saves
   the pictures in `target/reports/render` (`sword`, `sword-windup`, `sword-swing`, `sword-thrust`,
   `blackjack-windup`, `blackjack-swing`, `bow-halfdraw`, `bow-draw`).
5. Done: each PNG exists and the game has exited with code 0. Look at every picture before you commit it.
6. To compare with the generated textures, add `--generated-textures` to the same command and give the picture another
   name. The walls, floors, wood, ground, straw, leather, cloth, iron, mail and rope then wear the textures the
   game paints in code instead of the CC0 photo scans from ambientCG. Done when the two pictures differ only in their surfaces.

### Gameplay pictures

The README shows twelve pictures from real play, named `docs/screenshots/play-*.png`.
Each one comes from a short scripted run, not from a held pose. Make them on a machine with a GPU and ffmpeg:

```sh
./localPipeline.sh pictures
```

1. The stage builds the release binary and runs `scripts/play_pictures.sh`. Then it makes the 960-pixel copies in
   `docs/screenshots/small/` that the README shows.
2. The script reads `docs/media/scripts/pictures.txt`. Each row names a picture, the frame to keep,
   the texts that the game's report of that frame must show, and the game options (mission, spawn, equipment).
   Each text is one whole field of the report, for example `bark none` or `at 0.25,0.00,13.20`. A semicolon
   separates two texts.
3. For each row it plays the input script `docs/media/scripts/<name>.txt` with a fresh save folder and
   records the named frame in a work folder. When every row has run and every picture has passed the size check,
   it copies the pictures to `docs/screenshots/<name>.png`. If anything fails, `docs/screenshots` stays as it was.
4. Every run gets the game options `--no-hud --quality ultra`: clean pictures at the best preset. They come after the
   options of the row. To change them, set one variable; it replaces both, so name every option you want, for example
   `RR_PICTURE_OPTIONS="--no-hud --quality ultra --no-music" ./localPipeline.sh pictures`.
   `RR_PICTURE_OPTIONS="--no-hud --quality high"` takes them with another preset, and `RR_PICTURE_OPTIONS=""` takes
   them with the HUD at the default preset. The rows of `pictures.txt` hold no `--no-hud` or `--quality`: the
   headless check below plays the same rows, and `--headless` refuses both.
5. To take only some pictures, run the script itself:
   `scripts/play_pictures.sh target/release/rust_and_robbery docs/screenshots play-candle play-bow`.
   The script does not remake the small copies; `./localPipeline.sh pictures` does, also for `main-menu.png`.

The twelve scenes, in the order of the list:

| Name | Scene |
|---|---|
| `play-shadow` | Crouched in the dark at the guild warehouse while Sigrun walks by with her lantern (autoplay run). |
| `play-spotted` | The thief walks towards the torches at the mansion gate; Gustav spots the thief and shouts. |
| `play-knockout` | A blackjack blow from behind; Henrike lies on the ground, and the thief steps back. |
| `play-bow` | The bow fully drawn in the dark street, aimed at Gustav, who has not seen the thief. No arrow has left. |
| `play-candle` | The thief pinches out the candle on the rampart of the practice yard; its smoke rises. |
| `play-kitchen` | Crouched by the pantry door of the mansion kitchen; Ottilie, the servant, crosses before the burning hearth. |
| `play-mansion` | The mansion court: the house with its lit front door on the left, Gustav with his lantern at the gate on the right, his back to the thief. |
| `play-hall` | The mansion hall: the stair and the gallery torches; Bruno walks away, 3 to 5 m off, his back to the thief. |
| `play-brazier` | The warehouse hall with its burning brazier; Lorenz walks past it on his round without looking at the thief. |
| `play-quay` | The quay at night: the moon over the warehouse roof, the torch at Ewald's hut and Ewald standing beside it. |
| `play-gate` | Gustav at the mansion gate between its two burning torches, lantern in hand, looking along the wall, not at the thief. |
| `play-duel` | The thief walks up to Gustav at the mansion gate with the sword. He sees it coming; a cut from the right lands, and he jolts back. |

To change a frame or a spawn, edit its row in `pictures.txt`, nowhere else. Then check the scene without a GPU:

```sh
cargo test -p rr_game --test media_pictures -- --nocapture
```

The test plays each scene headless and prints the frames in which its event is on screen (the "window").
It fails when the frame of a row lies outside its window, or when the report of that frame does not show the texts
of the row.

Done: the script prints `play_pictures: 12 pictures taken` and the stage prints `PIPELINE PASSED`.
Look at every picture before you commit it.

### Clips

Short GIF clips come from the scripted autoplay run. Make them on a machine with a GPU and ffmpeg:

```sh
./localPipeline.sh clips
```

The run gets `--no-hud --quality ultra`. Set `RR_CLIP_OPTIONS` to replace both, for example to an empty value for clips
with the HUD.

The stage records every 6th frame of one rendered autoplay run, cuts the run at the lesson
changes that the scripted player prints, and writes three clips to `docs/media/`. Four more clips play a scene of the
picture list; `docs/media/scripts/clips.txt` names the scene, the first and the end frame of each:

- [Sneaking past Gerald](media/sneak.gif) (`docs/media/sneak.gif`)
- [Drawing and shooting the bow](media/bow.gif) (`docs/media/bow.gif`)
- [Putting out a candle](media/douse.gif) (`docs/media/douse.gif`, scene `play-candle`)
- [Leaving the yard and completing the tutorial](media/complete.gif) (`docs/media/complete.gif`)
- [Bruno walks past the thief in the mansion hall](media/pass.gif) (`docs/media/pass.gif`, scene `play-hall`)
- [A knock-out from behind](media/knockout.gif) (`docs/media/knockout.gif`, scene `play-knockout`)
- [A sword fight at the mansion gate, with a parry and a block](media/duel.gif) (`docs/media/duel.gif`, scene `play-duel`)

A busy clip is made smaller until it is under 3 MB: first 96 and 64 instead of 128 colours at 480 pixels wide, then 64
and 48 colours at 440 pixels wide.
Done: the stage lists the seven files, each under 3 MB, and prints `PIPELINE PASSED`.

### Checks

Run these after every change to this manual. Each one prints no error when it passes.

```sh
./localPipeline.sh tools markdown mermaid
```

- `markdownlint-cli2` checks the Markdown style. Done: it reports 0 errors.
- `check_links.py` checks every relative link and image. Done: it prints `link check: PASSED`.
- The `mermaid` stage renders every diagram. Done: it prints `mermaid: N diagrams rendered`.
