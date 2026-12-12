# Menu look and screen flow

Purpose: describe how the menus look, how the player moves between the screens, and how to take screenshots of each screen.
Requirements: WISH-016 (main menu and mission choice) and WISH-018 (a lord's hall look with a tavern feeling).
Rules of the menu itself (entries, locks, best runs): [the menu design](menu.md).

## 1. What the player sees

- **Table.** A dark oak table, seen from above. A candle burns in the top right corner and its warm light flickers. An ale mug, three dice and four coins lie on the table. The corners are darker (a warm vignette).
- **Banners.** Two hanging banners in wine red and moss green with ochre trim frame the card.
- **Card.** A sheet of parchment with burnt edges holds every menu page. A small coat of arms sits in its top left corner. A red wax seal with a crossed key and spoon pins its lower right corner.
- **Fonts.** Titles use UnifrakturMaguntia (a blackletter font). Everything else uses IM Fell English. Both are built into the game; see [the provenance list](../provenance.md).
- **Selection.** The chosen row gets a small dagger on its left and an ink line under it. The line draws itself from left to right in 0.3 seconds.
- **Confirm.** When the player takes a row, the candle flares up for a moment.
- **Disabled rows.** A row that cannot be taken is faded. A short, funny reason stands under it, for example "Nothing to continue. You have not stolen anything yet."
- **Job board.** The Missions page is a wooden board. Each job is a notice pinned with a nail, in campaign order:
  - a finished job carries a red DONE stamp and its best loot and time;
  - an open job shows that it is waiting;
  - a locked job is a sealed letter: a wax seal and the reason it is locked.
- **Briefing.** Taking a job opens its briefing on the card: the contact's words, the required objectives, and the rows "Take the job" and "Back".
- **Pause menu.** In a level, Esc shows the same card over the darkened game. Game time stops while it is open.
- **Journal.** In a level, J shows a wider parchment card over the darkened game, with the coat of arms and the wax seal (WISH-015). The mission title is in blackletter. The left column holds the task to do now and its hint; the right column lists the lessons (tutorial only), the job's tasks, the extra credit and the loot. A quill tick marks a finished entry, a pointing hand (☞) the task to do now, and a dot an open entry. Game time stops while it is open; J or Esc closes it.

All pictures are painted by code at start-up (`crates/rr_game/src/menu/art.rs`). No image files are downloaded.

## 2. Controls in the menus

| Input | Effect |
| --- | --- |
| W or Up arrow | Choose the row above. |
| S or Down arrow | Choose the row below. |
| Enter or Space | Take the chosen row. |
| Esc | Go back one page. On the main page, Esc moves to Quit. |
| Mouse over a row | Choose that row. |
| Mouse click on a row | Take that row. |

The Controls page reads the real key bindings, so it always shows the keys the game uses.

## 3. Screen flow

View purpose: show every menu screen and the action that leads from one to the next.

```mermaid
flowchart TD
    Start([Game starts]) -->|normal launch or --menu| Main[Main menu]
    Start -->|--mission, --autoplay, --screenshot, --headless or --frames| Level[Level]
    Main -->|Continue: load the quicksave| Level
    Main -->|New game: forget the career| Brief[Briefing]
    Main -->|Missions| Board[Job board]
    Main -->|Controls or Credits| Page[Read-only page]
    Page -->|Enter or Esc| Main
    Main -->|About| About[About page]
    About -->|Enter: open the project page| Browser([System browser])
    About -->|Esc or Back| Main
    Main -->|Quit| Exit([Game closes])
    Board -->|take an open or done job| Brief
    Board -->|Back or Esc| Main
    Brief -->|Take the job| Level
    Brief -->|Back or Esc| Board
    Level -->|Esc| Pause[Pause menu]
    Pause -->|Resume or Esc| Level
    Pause -->|Quit to main menu| Main
    Level -->|J| Journal[Journal]
    Pause -->|Journal or J| Journal
    Journal -->|J or Esc| Level
    Pause -->|Quit| Exit
    Level -->|job done| Debrief[Debrief]
    Level -->|player falls| Death[Death screen]
    Debrief -->|Enter or Esc: next job| Board
    Debrief -->|R: play again| Level
    Death -->|R: restart| Level
    Death -->|Esc| Main
```

## 4. Take the screenshots

Do these steps in the repository root. You need a machine with a GPU.

1. Build the game: `cargo build --release -p rr_game`. The build is complete when the command ends with `Finished`.
2. Run one command for each screen from the table below. Each command opens a hidden window, waits a few frames, saves the picture and exits.
3. Check that each PNG file exists and shows the screen named in the table. A fresh `--save-dir` gives a fresh profile: free choice of jobs is on, so every job is open and none is done.

| Screen | Command |
| --- | --- |
| Main menu | `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --menu --screenshot main_menu.png` |
| Job board | `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --menu jobs --screenshot job_board.png` |
| Controls | `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --menu controls --screenshot controls.png` |
| Credits | `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --menu credits --screenshot credits.png` |
| About | `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --menu about --screenshot about.png` |
| Briefing of the next job | `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --menu briefing --screenshot briefing.png` |
| Pause menu over the tutorial | `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --menu pause --screenshot pause_menu.png` |
| Journal over the tutorial | `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --menu journal --screenshot journal.png` |

## 5. Known limits

- Menu sounds: the menu sends a `MenuSound` message (`Move`, `Page`, `Confirm` or `Back`). The sound module plays a knock on the table, a parchment rustle, a coin clink or a soft thud ([DEC-SND-009](../decisions/0003-sound-effects.md)). A tavern murmur and a lute are not made yet.
- The game behind the pause card is darkened, not blurred.
