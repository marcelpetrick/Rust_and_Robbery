<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Story: the yard and five jobs

Purpose: describe the one plot that ties Old Benedikt's practice yard and the five jobs of the campaign together. Use this
page when you write a briefing, a debrief, a journal hint or an item line, and before you build a new job.

This page contains spoilers for the whole campaign, the ending included.

- Requirements: WISH-039 (the plot and the reveal), WISH-040 (five jobs, retry), WISH-041 (layouts, the dark last house),
  WISH-042 (servants and apples), WISH-080 (five real jobs, one plot, a plot review first). Rules: PRD-002 (no magic),
  PRD-003 (fixed order behind the free-choice setting), PRD-007 (no reward or penalty for kills). See
  [the owner's wishes](../decisions/0002-owner-wishes.md) and [the vision](../vision.md).
- Status: text only. The yard and jobs 1 and 2 are built. Jobs 3 to 5 are planned (plan v0.7.0-look, D61 and D68). Release
  v0.7.0 changes no game text.
- The built jobs: [Mission design](missions.md) holds their texts, layouts and routes. Where this page and the code
  differ for a built job, the code is right.
- Words used on this page:
  - **Today** means what the game shows now.
  - **Planned** means text or a rule that is not in the game yet. The owner can still change it.
  - **Both debriefs** means the success and the partial debrief of one job. A partial result still completes a job.
  - **Item line** means the short description of an item (`ItemDef::blurb`). Today the game does not show item lines on
    pickup, so no story fact depends on one.

## 1. The jobs at a glance

| Job | Title | Stable id | Contact | Status | Release |
|---|---|---|---|---|---|
| Yard | Old Benedikt's Practice Yard | `tutorial` | Old Benedikt | Built | v0.1.0 |
| 1 | The Merchant's Mansion | `mansion` | Mother Wrenna | Built | v0.2.0 |
| 2 | The Guild Warehouse | `warehouse` | Mother Wrenna | Built | v0.2.0 |
| 3 | The Charter House | `archive` | Mother Wrenna | Planned | v0.14.0 |
| 4 | The Lantern Feast | `feast` | Mother Wrenna | Planned | after v0.14.0 |
| 5 | The Vigil at Krähenfeld House | `vigil` | Old Benedikt | Planned | after v0.14.0 |

The titles and ids of jobs 3 to 5 are working names. The release of each new mechanic is in the row of its wish in
[the owner's wishes](../decisions/0002-owner-wishes.md).

## 2. The plot in short

1. An unnamed foundling wants to be a thief. Old Benedikt takes them on in his practice yard. The last lesson is to steal
   his lucky spoon.
2. Mother Wrenna, a fence, gives the apprentice two jobs for an unnamed client: a saint's toe from a merchant's mansion,
   and a toll seal from the Harbour Guild. The client is Ludolf Krähenfeld, a charming, broke nephew in green gloves.
3. Ludolf's uncle, old Eberhard Krähenfeld, is the richest man in town, and he is dying. Without a will, Ludolf takes
   everything. Everyone knows that a will exists.
4. Job 3: Ludolf wants to read the will first. The apprentice steals the will casket from the town archive. It holds only
   a note: the old man took his will home to his iron closet.
5. Job 4: Ludolf pays Wrenna in clipped coin and books her thief for the night after his uncle dies. Wrenna sends the
   apprentice to rob him at his own lantern feast. His writing case shows the plan: a forged will, a swap in the closet
   on the vigil night, and a letter that tells the watch to hang "a known thief" for it. While the apprentice takes the
   case, the death bell rings. The old man has died of old age.
6. Job 5: Old Benedikt sends the apprentice into the house in mourning to take the true will and the forged one before
   the third bell.
7. At dawn Benedikt brings both wills and all the evidence to the aldermen. The true will leaves everything to the old
   man's son, whom Benedikt carried to the foundling house nineteen years ago. The lucky spoon was his fee. The
   apprentice is the son.

The one sentence version: the thief Ludolf hires to take the blame is the heir he wants to rob.

## 3. Cast

Today, in the game:

| Who | Role |
|---|---|
| The player | An unnamed apprentice thief. Wrenna calls them "dear". No text gives a name or a gender before the reveal. |
| Old Benedikt | Mentor. Runs the practice yard, is rude and counts his spoons. Sends the player to Wrenna. |
| Gerald | Benedikt's practice guard, who "takes it very seriously". |
| Grimalkin | Benedikt's yard cat. Has never been caught. |
| Mother Wrenna | Fence behind a turnip stall. Calls everyone "dear", keeps cats, judges hats. Gives jobs 1 and 2. |
| Albrecht Fuchs | Cloth merchant of job 1. Owns half the docks. Keeps a list titled "People Who Owe Me". |
| Mansion staff | Gustav, Henrike, Konrad, Bruno, Ottilie; Duchess the cat and Brutus the dog. |
| Harbour Guild staff | Ewald, Sigrun, Lorenz, Matthias, Pieter; Anchor the dog. |

Planned, new in jobs 3 to 5 (names accepted by the owner on 2026-12-24, question Q54 b):

| Who | Role |
|---|---|
| Eberhard Krähenfeld | The richest man in town: banker, collector of relics and oddities. Old and ill; dies of old age during job 4. The father. His family mark is a crow ("Krähe" is German for crow). |
| Ludolf Krähenfeld | His nephew, and his heir by law if there is no will. Charming, broke, green gloves. The antagonist. The player never meets him (section 4.6). |
| Magister Anselm Dürr | Keeper of the Charter House. Never sleeps, reads all night. |
| Mother Wrenna | As today. Gives jobs 3 and 4. Keeps the Book of Deposits after job 3. |
| Old Benedikt | As today. Holds the secret. Gives job 5. |

## 4. Backstory, law and the frame

Decide these facts once and use them everywhere.

### 4.1 Backstory

- Nineteen years ago Eberhard had a son outside marriage. He paid Benedikt, then a working thief who knew every back door
  of the house, to carry the baby to the foundling house at night and to keep quiet.
- Benedikt took the twelfth spoon of the family silver as his fee. It has a crow on its handle.
- The foundling house clerk wrote in the Foundling Book: "Brought in by B., trade not admitted. Paid for by a gentleman
  who asked not to be written down." The clerk drew a crow instead. The town keeps the old foundling books in the
  Charter House.
- Years later the grown foundling walked into Benedikt's yard, wanting to be a thief. Benedikt knew the family frown,
  took them on and said nothing. To the player, the yard briefing is a first meeting.
- The yard's lucky spoon is that twelfth spoon.

### 4.2 The law of the town

1. Without a will, the nearest legitimate kin takes everything: Ludolf. A will can leave it to anyone, a son born outside
   marriage included.
2. Eberhard told the aldermen that he made a will. A known will that is lost holds up the estate for a year and a day.
   Ludolf's creditors will not wait that long.
3. A later will beats an earlier one, if it is witnessed and sealed.

The player reads rules 1 and 2 in both job 3 debriefs and rule 3 in both job 4 debriefs.

### 4.3 Ludolf's plan

Ludolf does not know what the true will says or on which day it was signed. So he forges one and makes the true one
disappear.

1. **The forgery.** A will in the old man's hand, practised forty times. It is dated two days before the feast, the last
   afternoon Ludolf sat alone at the sickbed. Ludolf witnesses it and stamps it with the Harbour Toll Seal from job 2.
2. **The swap.** On the vigil night, at the third bell, Ludolf burns the true will and puts the forgery in the iron
   closet. He has three reasons:
   - He cannot know that his date is the later one, so the true will must not exist when the wills are counted.
   - While the old man lives, he can write a newer will. So the swap waits for the death.
   - "A will in the nephew's pocket convinces nobody. A will in the old man's closet convinces everybody."
3. **Where the forgery waits.** In Ludolf's room in his uncle's house, under the hired swords, until the third bell. His
   slip says so: "The new one stays in my room at my uncle's till then."
4. **The culprit.** The closet key hangs on the corpse, in front of the mourners. An opened closet with no culprit points
   at the one who gains. So Ludolf books Wrenna's thief, "the one who did Fuchs and the Guild", for "the gold only,
   leave the papers". He writes to the captain of the watch that a known thief will break into the closet on the vigil
   night. At dawn the watch has its thief, and the will in the closet is the forgery.

### 4.4 Why Ludolf keeps to his plan after job 4

He knows that his writing case was stolen at his own feast. He carries on because:

- The will is read at dawn after the vigil. He has no other night.
- The forgery was never in the case. It lies in his room.
- He borrowed from every guest, so he suspects every guest, not the booked thief.
- Whoever has the case cannot show it to the aldermen without hanging for the theft.

### 4.5 The death

Eberhard dies of old age during the feast. Nobody helps him along. Ludolf throws the feast early because his creditors
will not wait. Both job 4 debriefs close the question: three doctors agree it was old age.

Why not a murder: a murder needs its own evidence and payoff, the player can never confront Ludolf, and the forgery works
without it. It also keeps the tone of jobs 1 and 2.

### 4.6 Ludolf is heard, not met

Ludolf is never a guard or a person in a level. So no player can knock him out or kill him, and no debrief has to know his
fate (PRD-007).

- Job 4: he holds court in the striped tent of the high table. The flap is laced from inside.
- Job 5: he keeps vigil in the wine room behind a barred door.
- In the level data each is a closed wall with a door leaf as a solid prop. No key or lock pick opens it.
- He is present through his laugh behind the door and the candlelight under it.
- Check: no person named Ludolf in either layout (a test per level).

### 4.7 Timeline

| When | What |
|---|---|
| Nineteen years ago | Benedikt carries the baby to the foundling house. |
| Yard, jobs 1 and 2 | The apprentice learns the trade and builds a reputation. |
| Some nights before the feast | Job 3, the Charter House. |
| Two days before the feast | The date on the forged will. |
| The feast night | Job 4. Eberhard dies. |
| The next night | Job 5, the vigil. The body lies in state. |
| Dawn after the vigil | The will is read. |

## 5. The yard (built, v0.1.0)

- **Client:** Old Benedikt.
- **Target:** Benedikt's lucky spoon (5 crowns). Then leave by the gate unseen.
- **New mechanic:** the eleven lessons of the trade: walk, sprint, crouch, jump, climb, candles, sneaking past Gerald,
  the bow.
- **Built for v0.11.0, not released yet:** Gerald fights with a wooden practice sword. The first time in a visit that he winds up at the
  apprentice, Benedikt's line says how to block (see the
  [user manual](../user_manual.md#11-tutorial-walkthrough)). It is a hint, not a lesson: the yard keeps its eleven
  lessons.
- **Level sketch:** Benedikt's yard with a gate, crates, a rampart, archery butts and his cat. See the
  [user manual](../user_manual.md) for the lessons.
- **Twist:** none on the surface. The spoon is the twelfth Krähenfeld spoon. Only the job 5 debriefs say so.
- **Planned text changes** (not in the game yet, no change to the lessons):
  - The pickup name becomes "Benedikt's lucky spoon, the one with the crow". The spoon model gets a crow on the handle.
  - The spoon hint ends "It is the one with the crow. He is fond of it."
  - Optional: Benedikt's chest note gains "Also: the spoon is not for sale. Not even to you."
  - The yard briefing stays as it is. It is near its word limit, and it must read as a first meeting.

## 6. Job 1: The Merchant's Mansion (built, v0.2.0)

- **Client:** Mother Wrenna, for an unnamed client. Planned meaning: the client is Ludolf. He wants a relic as a gift
  for his rich uncle, a relic collector, to win back his favour. It does not work.
- **Target:** the Silver Reliquary Box (200 crowns), with a saint's toe in it, "allegedly".
- **New mechanic:** the first real house: climbing a tree to a balcony, keys under flowerpots, a dog and a sleeper.
- **Level sketch:** Albrecht Fuchs's mansion on Linden Row with a garden, cellar, ground and upper floor. See
  [Mission design, Mission 1](missions.md#3-mission-1-the-merchants-mansion).
- **Twist today:** Fuchs's strongbox holds a list titled "People Who Owe Me". "You are not on it. Yet."
- **Planned text change:** the strongbox note becomes "A ring, a purse and a list titled 'People Who Owe Me'. The first
  name is 'L. K.', underlined twice. You are not on it. Yet." This is Ludolf's first trace.
- **Pays off later:** the toe comes back in job 5, in the old man's cabinet, labelled in his hand "Ludolf's gift. Goat,
  probably." The true will leaves everything to the son "except the goat's toe".

## 7. Job 2: The Guild Warehouse (built, v0.2.0)

- **Client:** Mother Wrenna, for an unnamed client who "wants to use it to cheat the guild". Planned meaning: Ludolf,
  who is broke and needs cash.
- **Target:** the Harbour Toll Seal (150 crowns). It "turns any scrap of paper into a legal fact".
- **New mechanic:** height: a drainpipe climb, a skylight, a loft and a roof lookout.
- **Level sketch:** the Harbour Guild warehouse on Salt Quay, with a hall open to the rafters and an office above it. See
  [Mission design, Mission 2](missions.md#4-mission-2-the-guild-warehouse).
- **Planned text change:** the briefing says "My client, a gentleman in green gloves, wants to use it to cheat the
  guild." That adds 5 words (182 to 187); the word-count test and [Mission design](missions.md) change with it.
- **Twist:** none in the game today. The seal is a tool for forgery, and the client who buys it is the antagonist.
- **Pays off later:** Ludolf stamps his forged will with this seal. Wrenna says in job 4 that he "bought his seal from
  me", and Benedikt calls the forgery "stamped like a barrel of herring" in job 5.

Jobs 1 and 2 also build the reputation that gets the apprentice booked in job 4.

## 8. Job 3: The Charter House (planned, v0.14.0)

- **Client:** Mother Wrenna, for "the gentleman in green gloves".
- **Target:** the Krähenfeld Casket (silver, 150 crowns) in the Ark of Wills, an iron cage in the charter room. Second
  required item: the Book of Deposits on Dürr's desk (0 crowns). Loot target: 350 of 700 crowns.
- **Why now:** Eberhard is dying. Ludolf wants to read the will before the town does, and wants the record of his visits
  gone.
- **New mechanic:** lock picking (WISH-069) on doors and the Ark cage. Every lock also has a key, so a player who
  dislikes the small game has a key route. The mansion strongbox stays the hardest lock.
- **Twist:** the casket holds only a note in the old man's hand: 'Taken home. Clerks can be bribed. My closet cannot.
  E. K.' The Book of Deposits shows that "L. K." asked three times to see the will.

Level sketch:

- **Place:** the town's archive tower, three floors and 12 m high, beside the council hall. A walled court with a herb
  garden and a well. A vaulted undercroft below. A river lane along the north wall. About 36 m x 40 m.
- **Routes:**
  1. *The Scaffold* (no key): the masons' scaffold on the east face, the roof hatch, down to the charter room.
  2. *The Drain* (lock pick): the drain grate in the river lane, the undercroft, the spiral stair.
  3. *The Porter's Keys* (keys only): the sleeping porter's key ring, the front door, the Ark key from Dürr's desk while
     he trims the lanterns.
- **Light and fog:** no open flame among the parchment, so the reading rooms are dark. Shielded lanterns, Dürr's shielded
  reading lamp, torches at the gate. Medium fog in the river lane.
- **People:** 8, of them 5 armed: the porter (asleep), Dürr (awake, reading), a copyist apprentice, a lookout on the
  tower, a watchman at the gate, three town watch on patrol.
- **Animal:** Vellum, the archive cat, employed against mice.

Briefing (Mother Wrenna; `{forward}` stands for the player's key):

> Mind the turnips, dear. They bruise, like clerks. The job: steal the Krähenfeld Casket from the Ark of Wills in the Charter House, where the town keeps its deeds, debts and last words. Bring three hundred and fifty crowns as well. Old Eberhard Krähenfeld, the richest man in town, is dying; his doctors have stopped charging him, which is how you can tell. My client wants to read the old man's will before the town does. He is the gentleman in green gloves who bought the toe and the seal, and he pays on time, which I find suspicious in a gentleman. No open flame is allowed among the parchment, so the archive is dark and the clerks are proud of it. The Ark is an iron cage with a proper lock: pick it, or take the key from Magister Dürr's desk. He never sleeps, but he does read. My client also wants the Book of Deposits from that desk. He will not say why, so I will read it first. Masons are mending the tower: walk into their scaffold with {forward} to climb. The porter sleeps on the other keys. My cart waits in the river lane.

| Objective | Kind | Journal hint |
|---|---|---|
| Take the Krähenfeld Casket from the Ark of Wills. | Required | "The Ark is the iron cage in the charter room at the top of the tower. Pick its lock with {interact}, gently: force a pin and it drops with a scrape the whole tower hears. Or use the key from Dürr's desk. The casket is on shelf K. It is lighter than a rich man's casket should be." |
| Take the Book of Deposits from Magister Dürr's desk. | Required | "The book lies on Dürr's reading desk, under his nose. Wait until he gets up to trim the lanterns, then take it with {interact}. He reads slowly, but he looks up fast." |
| Get out to Wrenna's cart in the river lane. | Required | "Leave by any way you came and walk to the cart in the river lane. Press {map} if the lanes have moved. The river takes thieves and keeps them." |
| Find the Foundling Book of the year of the long frost. Benedikt asked for it and would not say why. | Optional | none |
| Leave without anyone raising the alarm. | Optional | none |

Item lines of the story items:

- Krähenfeld Casket: "Silver, a crow on the lid, and inside one note: 'Taken home. Clerks can be bribed. My closet
  cannot. E. K.'"
- Book of Deposits: "Three visits by 'L. K.', asking for the Krähenfeld will. Refused three times. The clerk underlined
  it, which for a clerk is shouting."
- Foundling Book: "The year of the long frost. One night is marked: 'Brought in by B., trade not admitted. Paid for by a
  gentleman who asked not to be written down.' The clerk drew a crow instead." A taken Foundling Book goes to Benedikt.

Debrief, success (Mother Wrenna):

> An empty casket with the family crow on the lid, and one note in the old man's hand: 'Taken home. Clerks can be bribed. My closet cannot. E. K.' My client will be furious. I will charge him for the fury. The book I keep: 'L. K.' asked three times to see the will, and the clerk underlined it. A client who wants a record gone is a client worth having a record of. No will, and the nephew takes it all. A lost will, and nobody takes anything for a year and a day. My client hates waiting. Your share is counted.

Debrief, partial:

> The casket, yes, the family crow on its lid, and in it one note: 'Taken home. Clerks can be bribed. My closet cannot. E. K.' The rest, no. Even the clerks steal more than that, dear, and they do it in daylight. The book I keep, for my own reading: 'L. K.' asked three times to see the will. No will, and the nephew takes it all. A lost will, and nobody takes anything for a year and a day.

Check: both job 3 debriefs contain "family crow", "My closet cannot", "L. K." and "a year and a day". The Foundling Book
objective contains "Benedikt asked".

## 9. Job 4: The Lantern Feast (planned, after v0.14.0)

- **Client:** Mother Wrenna, for herself. Ludolf paid the archive job on time, but in clipped coin, and has booked her
  thief for the night after his uncle dies.
- **Target:** Ludolf's writing case (60 crowns) in his study upstairs. Second required item: the purse of borrowed gold
  (160 crowns) in his locked bedroom. Loot target: 400 of 730 crowns.
- **Why now:** Wrenna wants her money and wants to know what her client is up to. Tonight Ludolf borrows from every guest
  against an uncle "who is not dead yet".
- **New mechanic:** natural ground (WISH-077): terraces, a dry fish pond as a hollow, a rise that blocks sight, fog in
  the hollows. Second: the satchel's weight limit (WISH-076). The purse is heavy, so a greedy thief is slow and loud.
  Third, planned with the level: guards notice a lantern that went dark. Without that rule the lit route is the easy one.
- **Twist (the turn of the campaign):** the writing case holds forty practice signatures, a copy of the letter to the watch and the slip with the
  plan. Taking it rings the town's death bell, once: Eberhard has died. The bell is a sound and changes no rule.

Level sketch:

- **Place:** the Weidenhof, Ludolf's mortgaged summer house outside the town wall, on the river meadows. A two-floor house
  with a terrace, a lawn of feast tables, an orchard, a kitchen garden, willows and reeds at the millpond. About
  70 m x 60 m, mostly outdoors.
- **Routes:**
  1. *The Willow* (no key): along the reeds, up the willow by the pond to the study balcony.
  2. *The Kitchen Garden* (key or lock pick): the gardener's shed key, the servants' door, the back stair.
  3. *Through the Feast* (lit and loud): across the lawn between the lantern strings, putting lanterns out on the way.
- **Light and fog:** paper lanterns on strings, each a small flame that can be put out; candles on the tables; the glow of
  the high table's tent. Away from them it is night. Thick fog in the hollows and over the pond.
- **People:** 11, of them 6 armed: six hired watchmen, the steward, two serving maids, a councillor asleep in the dry
  hollow and a guest who sings and shouts when he sees you. Ludolf stays in his tent.
- **Animal:** Prinz, Ludolf's lapdog. Loud, small, bribable with sausage from the tables.

Briefing (Mother Wrenna):

> Close the door, dear. The cats are listening. The job: steal the writing case of Ludolf Krähenfeld from his summer house, the Weidenhof, out on the river meadows, plus four hundred crowns of his silver. Ludolf is my gentleman in green gloves. He paid on time, as I said. In clipped coin, as I did not. Nobody pays me in clipped coin. He has also booked you for the night after his uncle dies. I do not trust customers who book funerals in advance. Tonight he throws a lantern feast for an uncle who is not dead yet, and borrows from every guest without leaving his tent. I want to know what he is up to, and I want my money. The writing case is in his study upstairs. The loans go into a purse in his locked bedroom; it is heavy, so mind your satchel. The garden falls in terraces to the millpond. Fog lies in the hollows, lanterns hang everywhere else, and every one of them can be put out. A hired watch walks the lawn, and a lapdog walks the hired watch. A punt waits in the reeds.

| Objective | Kind | Journal hint |
|---|---|---|
| Steal Ludolf's writing case from his study. | Required | "The study is upstairs, over the terrace. Walk into the willow by the millpond with {forward} to climb to the balcony, or take the back stair from the kitchen garden. Take the case with {interact}." |
| Take the purse of borrowed gold from Ludolf's bedroom. | Required | "The purse lies on the dressing table in Ludolf's bedroom. The door key hangs in the steward's pantry, or pick the lock. The purse is heavy: a full satchel makes you slow and loud, so hold {crouch} on the gravel." |
| Reach the punt in the reeds. | Required | "Go down the terraces to the reeds at the bottom of the garden. The hollows hold fog, the lawn holds lanterns. Press {map} for the way." |
| Find the list of everyone who lent Ludolf money. Wrenna collects lists of people who owe. | Optional | none |
| Leave without anyone raising the alarm. | Optional | none |

Item lines of the story items:

- Writing Case: "Walnut and brass. Forty tries at Eberhard Krähenfeld's signature, getting better towards the bottom; the
  copy of a letter to the captain of the watch: 'On the night of the vigil a known thief, the one who robbed Fuchs and
  the Guild, will break into my late uncle's closet. Hang him and the matter is closed.'; and a slip in his hand:
  'Vigil, third bell: the old one in the fire, the new one in the closet. The new one stays in my room at my uncle's till then.' The uncle was alive when all this was written."
- Purse of Borrowed Gold: "Every guest's loan, against an inheritance that is not his yet."
- Guest List: "Everyone who lent him money tonight. Half of them are on Fuchs's list too."

Debrief, success (Mother Wrenna):

> You heard the bell. That was the old man. The guests drank faster; Ludolf was paying. So that is what he is up to. Forty tries at his uncle's name, a letter that hangs a thief for whatever goes missing from the old man's closet, and a slip: 'Vigil, third bell: the old one in the fire, the new one in the closet. The new one stays in my room at my uncle's till then.' A later will beats an earlier one, if it is witnessed and sealed, and he bought his seal from me. He booked you to open that closet for him. A live uncle can write a new will by supper. Your name is not in the letter. Your description is. He will blame a guest for the case. He borrowed from every one of them, so he suspects every one of them. Whoever has the case cannot show it without hanging, so he keeps to his plan. Did he help the old man along? No. Three doctors watched him go, and for once they agree: old age. Ludolf only threw the party early. Go and see Benedikt. He knows that house better than he admits. Now, dear.

Debrief, partial:

> The bell was the old man. The case is enough to worry me, and the rest of the haul is too light to cheer me. Forty tries at his uncle's name, a letter that hangs a thief for whatever leaves the old man's closet, and a slip: 'Vigil, third bell: the old one in the fire, the new one in the closet. The new one stays in my room at my uncle's till then.' A later will beats an earlier one, and he bought his seal from me. A live uncle can write a new will by supper. He will blame a guest for the case. He borrowed from every one of them, so he suspects every one of them. Whoever has the case cannot show it without hanging, so he keeps to his plan. Did he help the old man along? No. Three doctors agree it was old age. Ludolf only threw the party early. Go and see Benedikt anyway. He knows that house better than he admits. Quietly.

Check: the briefing contains "In clipped coin" and "booked you". Both debriefs contain "the old man" in their first two
sentences, "third bell", "in my room at my uncle's", "A later will beats an earlier one", "seal from me", "new will by
supper", "blame a guest", "keeps to his plan" and "old age". The partial debrief does not contain "purse is too light".
The guest list objective contains "Wrenna".

## 10. Job 5: The Vigil at Krähenfeld House (planned, after v0.14.0)

- **Client:** Old Benedikt. The mentor who hid the secret is in the room when it comes out.
- **Targets:** Eberhard's true will (150 crowns) in the iron closet off his study, and Ludolf's forged will (0 crowns)
  in Ludolf's room in the east wing, guarded by the hired swords. Loot target: 450 of 750 crowns.
- **Why now:** the will is read at dawn. At the third bell Ludolf means to make his swap, and the watch expects "the known
  thief". The third bell is story time, not a timer in the rules.
- **New mechanic:** combat as redesigned (WISH-068, WISH-072). Two hired swords are alert all night. They take two or
  three hits, wind up before they strike, and every fight is loud. Fighting is possible and a bad plan. Second: arrows
  stay where they hit (WISH-073), so a thief who shoots must fetch arrows from lit places. Third, if it is built by
  then: the scullery maid helps for an apple (WISH-042).
- **Twist:** the true will itself is the reveal. Benedikt reads it in the debrief: the apprentice is the son.
- **Spooky, but no magic:** a house in mourning. Mirrors covered in black cloth, shutters closed, the body on a bier with
  four candles, two hired mourners "paid by the sob", the old man's collection of armour, a stuffed bear, death masks and
  relics in glass. A family chapel and a small graveyard. No ghosts. The house is haunted only by debt.
- **Full pay is a choice:** without the toe and without the closet gold the loot comes to 440 crowns, under the target.
  So only a thief who takes Ludolf's gift back, or does what Ludolf booked, gets full pay. The closet gold's item line
  says so: "Exactly what Ludolf booked you to take. Taking it is either very obedient or very rude." A test pins this.

Level sketch:

- **Place:** Krähenfeld House on Crow Hill, a stone town palace with a cellar, two floors and an east wing; a walled yard,
  a stable, the chapel and the graveyard with a lychgate. The wine room opens off the great hall. About 56 m x 60 m, the
  largest indoor level.
- **Routes:**
  1. *The Graveyard* (no key): over the graveyard wall, through the vestry, the servants' passage and the back stair.
  2. *The Stable Loft* (key or lock pick): the stable roof to the loft door of the east wing, into Ludolf's room behind
     the sword at his door.
  3. *The Great Hall* (bold): in with the mourners, past the bier, taking the closet key from the old man.
- **Light and fog:** the darkest level (WISH-041). Four candles at the bier, one torch at the gate, a lantern in the
  stable, a candle in Ludolf's empty room, a line of light under the wine room door. Thick fog in the yard and the
  graveyard.
- **People:** 12, the most; 8 armed, the most: six watchmen, two hired swords, the steward, the scullery maid and two
  mourners who see and wail but do not chase. Ludolf stays in the wine room.
- **Animals:** Moritz, the old man's deaf hound by the bier (smells, does not hear), and Widow, a black cat in the chapel.

Briefing (Old Benedikt):

> Sit down. Not there, that is the good chair. The job: steal the true will of Eberhard Krähenfeld from the iron closet in his study before his nephew Ludolf burns it. The old man died during Ludolf's feast last night. He lies in state tonight, and his will is read at dawn. Wrenna showed me what you found: forty practice signatures, a letter that hangs a known thief for whatever goes missing, and his slip about the third bell. The known thief is you. Congratulations, you have a reputation. Ludolf booked you for tonight, so the watch expects you, booked or not. Take the true will, and take his forged one from his room before he swaps them at the third bell. A will in the nephew's pocket convinces nobody. A will in the old man's closet convinces everybody. The aldermen would hang me for holding his case before they read it. He keeps vigil with the wine behind a barred door, and two hired swords guard his room. Do not fight them unless you enjoy losing. Mind the mourners. The closet key hangs round the old man's neck. He will not mind. My cart waits by the lychgate.

| Objective | Kind | Journal hint |
|---|---|---|
| Steal Eberhard's true will from the iron closet in his study. | Required | "The iron closet is off the study upstairs. Its key hangs round the old man's neck on the bier in the great hall. Take it with {interact} while the mourners blow their noses. Or pick the closet door, if your hands are steady." |
| Take Ludolf's forged will from his room. | Required | "Ludolf's room is in the east wing. His room is empty while he keeps vigil with the wine. The hired swords are not. One stands at the door; the other walks the wing. Come in through the stable loft, or throw a noise down the far end of the gallery and slip in while the door sword looks." |
| Get out to Benedikt's cart by the lychgate. | Required | "Out through the chapel and the graveyard to the lychgate. Hold {crouch} among the graves. The dead tell nothing. The dog might." |
| Find the case of crow spoons. Benedikt wants them counted. | Optional | none |
| Leave without anyone raising the alarm. | Optional | none |

Item lines of the story items:

- True Will: "Sealed with a crow. Heavier than it looks, for a sheet of paper."
- Forged Will: "Dated two days before the feast, on an afternoon when Ludolf sat alone at the sickbed. Witnessed by Ludolf,
  for Ludolf. Stamped with the Harbour Toll Seal. It is now legal to import."
- Case of Crow Spoons: "Eleven spoons in a case for twelve."
- Silver Reliquary Box (as in job 1, with its own item id): label "Ludolf's gift. Goat, probably."
- Gold Death Mask: "Of his father. The family resemblance is mostly in the frown."

Debrief, success (Old Benedikt):

> At dawn I walk into the reading with both wills, one of them stamped like a barrel of herring, his forty signatures, his letter to the watch and Wrenna's book. Nobody hangs the man who brings the will. They hang the man who wrote two. Now, the will. 'To my son, whom Benedikt, a thief, carried to the foundling house nineteen years ago, taking the twelfth spoon of my mother's silver as his fee, I leave this house and all that is in it, except the goat's toe.' Yes. The lucky spoon. I said it was lucky. I never said whose. The foundling clerk drew a crow in his book on the night I brought you in. Every alderman knows the family crow. Nobody will ask where the rest came from. Heirs are not asked; that is most of the point of being one. The old man knew his nephew. That is why he left it all to a son he never knew. You walked into my yard wearing his frown, so I took you on and kept quiet, as he paid me to. Of all the thieves in town Ludolf booked you. Wrenna calls it fate. I call it a small town with one good fence. A quiet hand is a rich hand, lad. Yours is now very rich.

Debrief, partial:

> At dawn I take both wills, one stamped like a barrel of herring, his forty signatures, his letter and Wrenna's book to the reading. Nobody hangs the man who brings the will. They hang the man who wrote two. 'To my son, whom Benedikt, a thief, carried to the foundling house nineteen years ago, taking the twelfth spoon of my mother's silver as his fee, I leave this house and all that is in it.' That is you, lad. You walked into my yard wearing his frown. The old man knew his nephew; that is why it all goes to you. The foundling clerk drew a crow in his book on the night I brought you in. Every alderman knows the family crow. Nobody will ask where the rest came from; heirs are not asked. Of all the thieves in town Ludolf booked you. Small town. The spoon was never lucky. It was a receipt. You left loot behind in a house you now own, which is the first sensible thing you have done.

Check: the briefing contains "third bell", "convinces everybody" and "hang me for holding". Both debriefs name Benedikt as
the one who brings the will, contain "both wills", "forty signatures", "letter", "book", "drew a crow", "family crow",
"heirs are not asked", "wrote two", "Of all the thieves in town Ludolf booked you", "wearing his frown" and "knew his
nephew" (compared without case). The crow spoons objective contains "Benedikt".

## 11. The ending

The ending beats the frame without a fight and without meeting Ludolf.

- The player takes both wills before the third bell. The swap cannot happen. The closet holds no will at all.
- At dawn Benedikt walks into the reading with both wills, the forty signatures, the letter to the watch and Wrenna's
  Book of Deposits. The true will names him as the man who carried the baby, so the aldermen have to hear him. The true
  will is not lost, so the estate is not held up.
- The proof of the son is the Foundling Book with the clerk's crow. It exists whether the player took it or not. The
  proof does not depend on the yard spoon.
- Nobody asks where the evidence came from: "Heirs are not asked."
- "Nobody hangs the man who brings the will. They hang the man who wrote two." At the third bell Ludolf comes out of the
  wine room and finds a closet without a will. At dawn he finds the aldermen.
- A player who also takes the closet gold did what Ludolf booked. The frame still fails: the closet holds no will, the
  forgery is in Benedikt's hands, and the letter that booked a thief for that closet is Ludolf's own.
- The coincidences are owned in the text: Ludolf picked the best-known thief, who happens to be the heir ("Small town").
  The foundling came to Benedikt's yard of their own accord ("wearing his frown"). The old man left everything to a son
  he gave away because he knew his nephew.
- The last line of the campaign is the game's tagline: "A quiet hand is a rich hand." Benedikt adds: "Yours is now very
  rich."

What pays off at the end:

| Set up | Paid off |
|---|---|
| The yard's lucky spoon | the will's "twelfth spoon" (both debriefs); "It was a receipt." (partial debrief) |
| The toe of job 1 | "except the goat's toe" in the will |
| The toll seal of job 2 | the forgery "stamped like a barrel of herring" |
| "L. K." in the Book of Deposits, and on Fuchs's list (planned text) | Ludolf's debts and his visits to the archive |
| The tagline | the last line of the job 5 success debrief |

## 12. Order of the jobs (planned, decided by the owner)

Free choice of jobs is on by default (WISH-036). With it, a player could read job 5 before job 3. The plan:

- With free choice on, the yard, the Mansion and the Warehouse stay open in any order.
- Job 3 opens when the yard and jobs 1 and 2 are done. Job 4 opens after job 3, job 5 after job 4.
- With free choice off, the fixed order of PRD-003 applies to all six, as today.

This changes the acceptance of WISH-036. The owner decided it on 2026-12-24 (question Q54 a). The check of WISH-036
changes when job 3 is built.

| Job | Line on the job board while it is locked |
|---|---|
| 3 | "Wrenna does not discuss the gentleman in green gloves with strangers. Finish the yard, the mansion and the warehouse first." |
| 4 | "Wrenna has not been paid in clipped coin yet. Finish the Charter House first." |
| 5 | "Nobody has died yet. Finish the Lantern Feast first." |

Planned board and manual lines that change with it:

- Free choice note: "The yard and Wrenna's first two jobs, in any order. The later jobs follow the story. Press Enter to
  switch."
- Free choice off: "Jobs open one at a time, in order, as your contacts learn to trust you. Press Enter to switch."
- Job board: "Pick a job and press Enter to read the briefing. Your contacts pay on delivery, not on enthusiasm."
- The user manual will say "Most jobs come from Mother Wrenna" and "the contact grumbles".

Because job 5 opens only after job 4, its briefing may name what the player did before. It needs no "Best played last"
notice.

## 13. Where each fact reaches the player

Rule: every fact the plot needs has at least one carrier that every finisher of its job reads. Item lines only repeat
facts. Colour that one text carries alone, such as why Benedikt kept quiet ("as he paid me to", job 5 success
debrief only), is not a plot fact.

| Fact | Carrier every finisher reads |
|---|---|
| The crow is the Krähenfeld mark | both job 3 debriefs ("family crow"), both job 5 debriefs ("drew a crow", "family crow") |
| "L. K." tried three times to see the will | both job 3 debriefs |
| The will is in the old man's closet | both job 3 debriefs (the note) |
| Law rules 1 and 2 | both job 3 debriefs |
| Law rule 3; Ludolf has the seal | both job 4 debriefs |
| The forty signatures and the letter to the watch | both job 4 debriefs, job 5 briefing |
| The swap at the third bell; the forgery in Ludolf's room | both job 4 debriefs, job 5 briefing, the forged will hint |
| Why the swap waits for the death | both job 4 debriefs ("new will by supper") |
| Why Ludolf keeps his plan after job 4 | both job 4 debriefs |
| Why the swap is needed at all | job 5 briefing |
| Why Benedikt waits for dawn | job 5 briefing |
| The death was natural | both job 4 debriefs |
| Benedikt carried the baby; the spoon was his fee | both job 5 debriefs (the will) |
| The proof of the son | both job 5 debriefs ("drew a crow") |
| Why nobody asks about the stolen evidence | both job 5 debriefs |
| Ludolf is beaten | both job 5 debriefs ("wrote two") |
| The coincidence | both job 5 debriefs |
| How the son came to the yard; why he inherits | both job 5 debriefs ("wearing his frown", "knew his nephew") |

Check: a test per job compares each carrier text with its key phrases, the "Check:" lines of sections 8 to 10.

## 14. Difficulty ramp

"Armed" counts patrols and sentries. Servants and sleepers do not count. Loot share is the loot target divided by all
loot in the level, world items and chest contents.

| Job | People | Armed | Animals | Loot target | All loot | Share | Required objectives |
|---|---|---|---|---|---|---|---|
| 1 Mansion | 6 | 4 | 2 | 300 | 790 | 38 % | 2 |
| 2 Warehouse | 5 | 3 | 1 | 250 | 615 | 41 % | 2 |
| 3 Charter House | 8 | 5 | 1 | 350 | 700 | 50 % | 3 |
| 4 Lantern Feast | 11 | 6 | 1 | 400 | 730 | 55 % | 3 |
| 5 Vigil | 12 | 8 | 2 | 450 | 750 | 60 % | 3 |

- From job 3 on, armed guards rise 5, 6, 8 and the loot share 50, 55, 60 %.
- Job 2 has one armed guard fewer than job 1 but a tighter share and more height. It counts as harder (owner,
  2026-12-24, question Q54 d).
- The guard count rises in job 5 because Ludolf told the watch to expect a thief. The antagonist makes the last job the
  hardest.
- Jobs 3 to 5 have three required objectives. The campaign test that expects two per mission must take the count per
  mission.

## 15. Tone rules

Follow these rules in every story text.

- **Dry and funny.** Jokes come from people being practical about bad things. Examples: "his doctors have stopped
  charging him, which is how you can tell", "which for a clerk is shouting", "The house is haunted only by debt."
- **No magic** (PRD-002). No ghosts, curses or omens. The spooky house is spooky because of black cloth, candles, a
  corpse and debt. A relic is "allegedly" holy.
- **Muted and believable.** Money, law, debts, wills and seals drive the plot. People act for plain reasons: Wrenna wants
  her money, Ludolf wants to pay his creditors, Benedikt protects his apprentice.
- **Each voice stays itself.** Wrenna says "dear", talks about cats, turnips and money, and is never surprised. Benedikt
  is rude, short and fond of his spoons.
- **Light on darkness.** The death is natural. Hanging is a threat, not a scene. Nobody is murdered.
- **The player has no name.** No text gives a name or a gender until the reveal. The reveal says "son" and "lad", as
  WISH-039 asks.
- **Short sentences.** Briefings tell the player what to steal, where it is, and at least one way in.
- **Unicode.** Names like "Krähenfeld" and "Dürr" are written in NFC. Count lengths by grapheme where the player sees
  them, and test with accents.

Text limits:

- A briefing has 120 to 200 words and contains "The job: steal the" (an existing test).
- A debrief has at most 220 words (planned test). The job 5 success debrief has 220 words. Before you add a sentence
  there, cut first: (a) "Wrenna calls it fate. I call it a small town with one good fence." (14 words), then (b) shorten
  "Heirs are not asked; that is most of the point of being one." to "Heirs are not asked." (9 words). Keep every phrase
  of its "Check:" line and the tagline.
- Words are counted by splitting at whitespace, as the campaign tests do.

## 16. How a new mission is checked

A new job is built only after its plot passes a review (WISH-080, owner wish of 2026-12-12).

1. Write or update the job on this page: client, target, why now, twist, new mechanic, level sketch, briefing,
   objectives and hints, both debriefs and the "Check:" phrases.
2. Ask for a plot review in a fresh context. The reviewer did not write the text. The reviewer answers one question:
   "Does the plot fit?" The review checks:
   - no clash with a built job, the yard or an earlier fact on this page;
   - cause and effect from job to job, and a reason for each character's choice;
   - every fact the plot needs reaches every finisher (section 13);
   - the tone rules (section 15) and the text limits;
   - the new mechanic is a real reason for the level.
3. Fix every HIGH and MEDIUM finding and review again. You are done when the verdict is "PLOT FITS" and no HIGH or
   MEDIUM finding is left.
4. Then build the job test first. Done when the campaign tests pass, including the phrase checks of the job, and an
   autoplay journey runs from the briefing to the debrief (WISH-080).
5. Update this page and [Mission design](missions.md) with the built text. Where they differ, the code is right.

## 17. The owner's decisions

The owner accepted each of these points on 2026-12-24 (question Q54 a to h in [the question list](../../questions.md)).
They are decided, not proposals. They take effect in the game when the job or feature that needs them is built.

- a) The order of the jobs with free choice on (section 12): the yard and jobs 1 and 2 in any order, then job 3, job 4
  and job 5. It changes the check of WISH-036 when job 3 is built.
- b) The names of the new cast and places: Eberhard and Ludolf Krähenfeld, Anselm Dürr, the Weidenhof.
- c) Old Benedikt is the client of job 5.
- d) Job 2 counts as harder than job 1 (section 14).
- e) "Guards" in WISH-039 means armed people.
- f) The lock picking of WISH-069 also opens doors and cages, not only boxes.
- g) Eberhard dies a natural death; it is no murder (section 4.5).
- h) An item shows its item line when you pick it up and in the satchel. The plot does not depend on it.
