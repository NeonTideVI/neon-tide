<p align="center"><img src="community/neon-tide-icon-512.png" width="128" alt="Neon Tide icon"></p>

# Neon Tide

A free, open-source save editor for **GTA VI story saves on PS5**, for Windows. Edit skills, cash and
bank, weapons, outfits, the map and the garage, including adding vehicles, weapons and whole outfits. Written in Rust: one `.exe`, no
installer, no internet needed.

- **Download:** the newest version is under [Releases](https://github.com/NeonTideVI/neon-tide/releases/latest).
  The program's own update check looks there too.
- **Step-by-step guide and FAQ:** <https://neontidevi.netlify.app>
- **Status:** works on the saves it was tested with: money, added vehicles, weapons and outfits
  were tried in the game. The save format is still only partly understood.

> Unofficial, fan-made tool. Not made or endorsed by Rockstar Games or Take-Two Interactive.
> Editing saves is at your own risk: keep a backup.

<p align="center"><img src="media/neon-tide-slideshow.gif" width="820" alt="Neon Tide screens one after another: the main screen, the Wardrobe, the Armory, adding vehicles, the Garage and the skills"></p>

<p align="center"><img src="media/ingame-tempesta.jpg" width="820" alt="A Pegassi Tempesta with the police look at a mod shop in the game"><br><sub>A Tempesta added with Neon Tide, with the police look, at a mod shop in the game.</sub></p>

## From a hobby project to a community project

Neon Tide started as a hobby project: one person, Rust, and a lot of evenings spent working out
the 32-bit hashes in a GTA VI save. It got further than expected. It decrypts the save, finds the values that
matter and writes them back exactly the way the game does. Now it has hit the limit of what one
person can work out alone.

A GTA VI save is a big JSON document, but almost none of its keys are readable. Each one is a
**32-bit hash** of a name, like `"$0x851442d9"`, and the names are unknown. Vehicle parts are the
same: a car is a list of 32-bit part hashes, and only a handful have a known name. Every hash that
someone identifies makes the tool safer and lets it do more.

**So this is a call to the community.** If you like puzzles, reverse engineering, Rust, or just
playing the game and noticing what changes in your save, you can help. You do not need to be an
expert. Comparing two of your own saves before and after one thing happened in the game is often
enough to identify a value.

## What already works

| Screen | What you can do |
|---|---|
| **Lucia and Jason** | Strength, Cardio and Focus (level 1 to 4), cash on hand, relationship level |
| **Buckme bank** | Checking and savings balances. Deposit boxes fill the way the game fills them. |
| **Garage** | Every vehicle in the save, with picture, class and plate. Type over a plate, swap a stored car's model *(experimental)*, remove a vehicle with its parts and trunk. |
| **Add vehicles** | A catalog of 194 vehicles (176 land, 18 aircraft) to order from the phone in the game. A police tab (SWAT truck, police Montagne and Maverick, the '19 Buffalo in seven departments' markings, police conversions) *(experimental)*. Copy a stored vehicle from another save *(experimental)*. Seven of the game's special versions, such as the Billionaire sky garage Cheetah *(experimental)*. The Pegassi Tempesta as the standard car or with the police look ("Police look, normal car", also for the '19 Buffalo); added Tempestas can be tuned. |
| **Armory** | Every weapon each character has, with its fitted parts and ammunition. Add weapons from a catalog of 66, each built with its stock kit, then choose mods per slot (572 to choose from). Give a weapon one of the game's 130 named finishes. Fill one kind of ammunition or all of them, give a weapon to the other character, top up meds. |
| **Wardrobe** | Each character's clothes and saved outfits. Choose the outfit to wear, put garments into an outfit or take them out, and add clothes from a catalog of 2,699 garments *(experimental)*. **+ Outfit** adds a whole outfit at once: 56 outfits taken from outfits the game saved, such as diving gear, a bathrobe, workout and beach outfits, and Naked. |
| **One-tap options** | Raise stats and skills together, reset physique, set the criminal profile to Professional, lift the map fog on the 489 of 837 cells the tool knows |
| **Share game data** | Optional, and asks first: sends a save the game wrote (never one the tool edited) to the community file on the project site. Only game data is kept, such as vehicle part lists and weapon kits, which helps the tool learn new builds. |

Safety is built into the way it works:
- A value is only written where the save has the layout the tool expects. Anything else is left
  alone, and that option is switched off.
- Every save it writes is decrypted again and checked before it replaces anything.
- A backup is kept of every file it overwrites.

## The limits: what the save does not let us do (yet)

Everything below comes from reading real saves and trying edits in the game. Most limits exist
because a name or a value is still unknown, not because they cannot be solved.

### The save as a whole

- **Unreadable keys.** About a hundred of the save's keys are known. The rest are 32-bit hashes
  with no name, so nobody knows what they hold yet. Neon Tide only changes a value when it knows
  the key and the save has the layout seen in real saves. Anything else is left alone.
- **Few saves, one game version.** The tool was tested on a small number of saves. A game update
  can change the format; when that happens, the affected options switch themselves off.
- **The game corrects values when it loads.** Money above a deposit box's limit is cut back to
  that limit, so extra money has to be spread over several entries. The carry limits for pistol
  and machine-gun ammunition, thrown weapons and meds are not known, so the tool uses cautious
  estimates that the game may cut back.
- **The map.** Only 489 of the 837 fog cells are linked to a place. The other 348 cannot be
  revealed until someone works out where they are.

### Adding vehicles

- **The phone's list.** It holds at most 40 vehicles and one of each model. A new vehicle is
  placed next to one that is out of a garage, so the save needs one.
- **Boats** cannot be delivered by the phone, so they are not offered.
- **Aircraft** arrive, but the phone lists them under a made-up name such as "Flying Machine".
  Their row has to borrow the item of a car, because the item an aircraft should use is not known.
- **Every vehicle needs a complete build:** its spec, its configuration, the item its row names
  and its full part list. Builds exist for 143 models. For models with no public build, the only
  option is a car a player shared from their own save. That car arrives as that player had it,
  with their paint job and mod shop parts.
- **Trailers, trains and some props** cannot be added: their spec names are not known.

### Car variants: where the tool struggles most

This is the hardest part of the save, and where help matters most.

- **Special versions** (the game's named variants, such as a story character's car): 279 are
  known by name, and the tool can recognise one in your save. It cannot build one from nothing:
  each needs its own part list, and no public source lists them. It can only copy one that is
  already in another save.
- **Liveries and kits** are items whose names are not known. Only the ones seen on a vehicle in
  a real save can be offered.
- **Police builds.** A police car is the civilian model with a second spec and extra parts (a
  siren bar, a partition, service rims and markings). Only a few of those parts have a name. The
  full police part list is known for only two models: the '19 Buffalo and the Montagne. Other
  police conversions are the civilian car under the police spec, and in the game they come out as
  plain cars.
- **The police item name is a guess.** It is confirmed for three models: the Stanier G2, the
  '07 Buffalo and the Bison 1800. A '19 Buffalo listed under the guessed name never showed up in
  the game, so it is now listed under the civilian name.
- **Department markings are mostly guesses.** The '19 Buffalo has eight police paint jobs. Two
  are matched to a department; the other six are a best guess until each is seen in the game.
- **The game changes what it is given.** Once a delivered car has been driven, the game writes it
  back with a slightly different part list, and it throws away part items copied from another
  save. Nobody knows yet which parts it adds or drops, or why.
- **Paid-edition reward vehicles** are left out on purpose.

## Where help is needed most

1. **Identifying JSON keys.** Most `$0x…` keys in the save have no known name or meaning. If you
   work out what a key holds (a stat, a timer, a mission flag), open a "finding" issue with how you
   know.
2. **Naming vehicle parts.** Part lists are hashes such as `0xb7ec0dd7` (that one is
   `cmn_siren_roofbar1_02`, the police roof light bar). Known names show which parts make a police
   car, a special version or a mod shop build.
3. **Police and special vehicles.** Six of the eight police paint jobs of the '19 Buffalo are a best
   guess, and the police spec items of most models are unconfirmed. A save in which you drove off in
   a patrol car of another model or department tells a lot.
4. **Clothes and outfits.** About 800 garments have no known name, and the 31 outfit slots and the
   states a garment can be in (sleeves rolled up, jacket open) are not identified. Two saves, before
   and after one change in the game's wardrobe, show a lot.
5. **The map.** 348 of the 837 fog cells are not mapped to a place yet.
6. **Testing in the game.** Options marked experimental need people who try them and report
   exactly what happened.
7. **Code.** Fixes, tests and features agreed in an issue first.

Good places to start reading:
- `neon-save-editor/src/save.rs` lists every key the tool knows, with a comment on how sure it is.
- `neon-save-editor/src/builds.rs` has the vehicle builds and what is known about parts.
- `neon-save-editor/src/weapons.rs` has the weapon catalog, kits, mods and finishes.
- `neon-save-editor/src/closet.rs` explains how clothes and outfits are stored.
- `vehicle-dump.cjs` prints the vehicles of a decrypted save, to compare two saves.

## How it works

A PS5 save (`SARC0000` and so on) is an encrypted, compressed JSON document whose keys are 32-bit
hashes. Neon Tide decrypts it (`src/codec.rs`), finds values by their hashed keys and patches them
in place without re-serialising the JSON (`src/save.rs`). Then it encrypts the save again and checks
that the result decrypts back to exactly what was written.

| Folder or file | What it is |
|---|---|
| `neon-save-editor/` | The program (Rust, egui) |
| `neon-save-editor/src/codec.rs` | Decrypting and encrypting the save |
| `neon-save-editor/src/save.rs` | Reading and writing the save document: every known key |
| `neon-save-editor/src/builds.rs` | Vehicle builds: spec, configuration and part list per model |
| `neon-save-editor/src/weapons.rs` | Weapon names, catalog, kits, mods and finishes |
| `neon-save-editor/src/closet.rs` | Clothes and saved outfits in the save |
| `neon-save-editor/src/garments.rs`, `outfit_presets.rs` | The garment catalog and the whole outfits (generated tables) |
| `neon-save-editor/src/share.rs` | The Share game data button |
| `neon-save-editor/src/ui.rs`, `wardrobe_ui.rs` | The screens |
| `assets/` | Pictures built into the program, with `assets/vehicles/_credits.txt` |
| `vehicle-dump.cjs` | Read-only look at the vehicles in a decrypted save (Node.js 22+) |

## Building

Install Rust from <https://rustup.rs>, then:

```
cd neon-save-editor
cargo build --release
```

The default Rust toolchain on Windows (MSVC) needs the Visual Studio Build Tools with the
"Desktop development with C++" workload. The program is at `target/release/neon-save-editor.exe`.

To try it on a save without opening a window:

```
target/release/neon-save-editor.exe --selftest path/to/SARC0000
```

This reads the save, tries every kind of edit in memory and checks that each one reads back as
intended. It never writes to the save. Open a save once in Neon Tide to get a decrypted copy
(`.jsav`) in its `NeonTide files\decrypted` folder for `vehicle-dump.cjs`.

## Contributing

Neon Tide is a community project, kept by a team of maintainers rather than one person. Anyone who
helps steadily can become a reviewer and later a maintainer: see [GOVERNANCE.md](GOVERNANCE.md).
Maintainers find how to review, merge and release in [MAINTAINING.md](MAINTAINING.md). Releases are
built by GitHub from the code here, so anyone can check what went into them.


Read [CONTRIBUTING.md](CONTRIBUTING.md) first.
In short: open an issue before larger work, keep one topic per pull request, and say how sure you are.

**Never post a save file in an issue or pull request:** a save contains your PlayStation account ID.
Describe what you found. If the save itself is needed, a maintainer will ask for it privately.

## Licence

Neon Tide is free software under the [GNU General Public License v3.0 or later](LICENSE).

Data, pictures and libraries it uses keep their own licences: see [CREDITS.md](CREDITS.md).
Grand Theft Auto and its names, characters and artwork belong to their owners.
