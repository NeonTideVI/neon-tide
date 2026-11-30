# Changelog

What changed in each version of Neon Tide. A release takes its notes from its own section here.

## New in 0.5.17

- Garage: the police Pegassi Tempesta (the Vice Beach patrol car, like the Valiant Tempesta) can be
  added with the game's own police build: 128 parts read from a patrol Tempesta driven in a save,
  light bar and markings included. Before, only a plain police conversion was offered. Tried in
  the game: delivered and driven.
- Garage: "Police look, normal car" for the police Tempesta and the police '19 Buffalo: the patrol
  car's parts, markings and light bar included, on the normal car. A police build cannot take fuel
  or be modded; this one can, because the game does not treat it as a police vehicle. It also gets
  the registration, wear and trunk rows the game keeps under a car it made itself. Tried in the
  game on the Tempesta.

## New in 0.5.16

- Wardrobe: + Outfit adds a whole outfit at once. 56 outfits cloned from the saved outfits of a
  save the game wrote (27 for Lucia, 29 for Jason), among them Naked (the body only, no clothes),
  diving gear, a scuba suit, workout, beach, bikini, bathrobe and the game's full sets. The outfit
  goes into the first empty outfit (or the one shown), and can then be worn. Tried in the game:
  the character wears the outfit when the save loads.
- Profile: the Professional switch shows the game's own temperament emoji (`blip_emoji_temperament_04`)
  instead of the drawn icon.
- Wardrobe: one more garment named (a teeth grill), from the hash database's new community lists.
- Armory: ammunition is a column of tiles, each with an icon of its kind of weapon (from
  game-icons.net) and a small amount field below it; healing items are pills with a pill or
  syringe icon and the amount; a round button with an ammunition icon, next to the meds button,
  fills the ammunition;
  the weapon list shows the same icons with the amount.
- Armory: a catalog of 32 weapons to add, each built with its stock kit, with Add all. Six of
  them are built exactly as seen in saves the game wrote; the others are marked TRIAL: built from
  the public part names and not yet seen in a game-written save. After adding a weapon, choose its
  mods per slot (sight, muzzle, magazine, grip and so on). The Armory also shows every weapon's
  fitted parts by name, and a picture of each weapon when one is put in `assets/weapons` (see the
  list of file names there). Paid-edition weapons and parts are not offered.
- Armory: the catalog now holds 66 weapons (was 32), 36 of them built exactly as seen in saves the
  game wrote. New: Hillinger Heathen, Kozlov Hind, Kozlov KVGA-12, Goodwin Comshot 12, AdB PD-90,
  Fairview Kalinga .50, Fairview FF-50 and FF-SR, Shrewsbury SMS-01, Hillinger M306, Scorpio
  Akulus, Girardi ES9 Burst, the launchers, the GPMG, more shotguns and SMGs, the machete, knuckles,
  bat, baton, pool cue, fishing rod and flashlight. Eleven weapons that were TRIAL are now
  confirmed. Mods to choose from: 572 (was 68), nearly all seen in a game-written save.
- Garage: seven of the game's special versions can be built (Version: in the vehicle's details),
  among them the Billionaire sky garage Cheetah, the RB Shaw workshop Sultan, Andrew Node's Thrax and
  the Leaflinks golden Toros. Their parts come from a car of that version the game built in a
  player's save, so they may carry that player's paint and mod shop parts. Trial builds.
- Share game data (menu screen, asks first): sends the open save, as the game wrote it, to the
  community file on the project's site. The site accepts only a genuine encrypted save (key,
  checksum and integrity seal), keeps only game data (vehicle part lists, weapon kits and parts,
  item and slot hashes) and not the file. A save Neon Tide wrote is never sent. The merged file is
  public at https://neontidevi.netlify.app/api/data. `--share <SARC> [--check]` does the same from
  the command line.
- Saves another editor wrote open again: the tool refused them ("layout could not be reproduced
  exactly") when the save document ended in a different number of zero bytes than the game uses.
  Those zeros are now allowed; an edited save gets the game's own padding.
- Fewer unknown names: sports items and tools in the Armory are named (American Football, Volleyball,
  Shovel, Arras Flasher...), a vehicle on the phone list whose entry names its spec without `_item`
  (the Bottcher 015A) is named, 57 more garments are named and 27 more can be added, and an unnamed
  garment says which kind it is ("Unnamed top"). Lists no longer draw over their headers when
  scrolled.
- Armory: a third page, Finishes, lists the game's named finishes of the selected weapon ("Quarter
  Mile ES9", "Raul's 1922"). Add one to the weapon, or Use it: it becomes the finish in use and the
  one before stays owned. A finish is a kit with no parts of its own, as the game stores it.
  Paid-edition finishes are left out. TRIAL: not tried in the game yet.
- In-game names: weapons go by the game's names (Girardi ES18, Hauners H-AT, Arras Bullhead,
  Hillinger Boomer, Brass Knuckles, Klose K17 MCD, Hillinger M306 TMR), a weapon with one of the
  game's 130 named finishes fitted goes by that name ("Raul's 1922", "The Silver 1922"), 50
  vehicles carry their maker's name (Declasse Akane, Piccia Furia), and the Booty Bang Nimbus is
  named. Names from OnlyMoisties/gta6-native-db, used with permission.
- Wardrobe (new, next to Armory): per character the saved outfits, the outfit being worn and the
  clothes. Add clothes from a catalog of 2,402 garments seen in saves the game wrote, put a garment
  into an outfit (in place of the one worn in that slot) or take one out, and choose the outfit to
  wear. The catalog holds 2,670 garments of 160 kinds, including helmets, headphones, rings and
  one-pieces. Garments have no shop names in any open source, so they are named by kind with their
  cut, style and colour ("Cardigan · slim fit, long sleeves · style 6 · colour 2"), and outfits by
  what they hold. Tried in the game: outfits and the outfit worn work; adding single clothes is
  still a trial.
- Muscle goes up to 16 (was 12): each Strength level spans 4, and the top level runs from 12 to 16,
  as the game accepts. Setting Strength to the top level gives 16.
- Armory: a weapon picture fills its frame exactly, without a band around it.
- Share is a round icon right of the save button, and asks in a small card before it sends.
- Home screen: a bin on each recent save moves that file to the Windows Recycle Bin (click it twice),
  where it can be restored. The footer links to the source code on GitHub.
- Saving without changes leaves a save exactly as it was: a fitness level another editor set above
  the game's range stays untouched, and the muscle amount is only reset when the strength level
  changes or lies outside that level's range (it is the progress towards the next level).
- Garage: a vehicle waiting on the phone list (not delivered yet) now counts as owned, so the same
  model is not offered a second time and refused when saving.
- GarlicSaves: Neon Tide now finds the save that GarlicTransfer unpacks for editing and lists it
  under Recent saves. That save is already unlocked by GarlicSaves, so Neon Tide opens it as it
  is and saves it back in the same form (the button says Save for GarlicSaves), with a backup.
  Then send it back to the PS5 with GarlicTransfer. A vehicle can also be copied from such a save.
- Cash: a wallet that already holds more than $20,000 (put there by another editor) keeps its
  amount when you change something else. Before, any save cut it to $20,000.
- The self-test (`--selftest`) also takes a save that GarlicSaves unlocked.

## New in 0.5.15

- Neon Tide is now a community project, open source under the GNU General Public License v3.0
  or later: <https://github.com/NeonTideVI/neon-tide>. Read the code, build it yourself, or help find
  the save's unknown values. Releases are now built by GitHub from that code.
- Getting your save: GarlicSaves, with its PS5 tool, is now named as the main save tool, next to
  NinjaSaves, in the Get started guide and on the start screen. The step-by-step guide still shows
  NinjaSaves.
- Updates: Check for updates in About now looks at the project's releases on GitHub, and Update
  downloads from there. The SHA-256 check is the same as before.
- Nothing changed in how saves are read or written.

## New in 0.5.14

- Garage: the police '19 Bravado Buffalo goes on the vehicle list under the plain Buffalo's
  name. Listed under a police name of its own, as before, it did not show up in the game at all.
  Its record still holds the police build, and the game builds a delivered vehicle from its
  record: that is how an aircraft arrives although the list names a car. On the phone, look for
  the '19 Bravado Buffalo. Untried, and still a trial build.
- The same goes for every police conversion except those of the Stanier G2, the '07 Buffalo and
  the Bison 1800: the game is known to list those three under their police names.
- A police vehicle added with an earlier version stays as it was written. To have it the new
  way, remove it in the Garage and add it again.

## New in 0.5.13

- A save that could not be written now says why. While changes were pending, the bottom bar
  kept showing the number of unsaved changes instead of the reason, so Encrypt and save seemed
  to do nothing.
- Garage: the list of a vehicle's versions no longer adds a second vehicle of the same model.
  Choosing another version, such as another department's markings on the police Buffalo,
  changes the one being added. A model the save already has is shown as such. Adding two made
  the save fail without a message.
- Garage, Police tab: a second kind of police conversion, "Police conversion with light bar",
  under Version. It is the civilian build under the game's police spec with five police parts
  added: the ones the game's own Police Montagne and patrol '19 Buffalo share, the roof light
  bar among them. Untried in the game: it may fit them, leave them off, or not deliver the car.
- The plain police conversion now says what was seen in the game. A Stanier G2 and an '07
  Buffalo built this way were delivered and kept, and the game added no police parts to them:
  expect a plain car.
- The program no longer closes at start when a folder it remembers has a name with certain
  non-English letters in it.

## New in 0.5.12

- The Phone screen is gone, and with it the round phone buttons on the characters' pictures.
  Neon Tide no longer reads or changes the contacts of a phone. A contact that an earlier
  version took off a phone stays off.

## New in 0.5.11

- Garage: the police '19 Bravado Buffalo can wear the markings of every department that drives
  it. Add it from the Police tab, then pick a department under Version:
  - Leonida Highway Patrol, matte black and tan: with the roof light bar, or without it, as
    the troopers drive it. Without the bar its lights may be missing.
  - Vice City Police, Vice Beach Police, Vice-Dale Police in both its liveries, Capri Police,
    Waning Sands Police and Belville Police.
- Only the paint job changes: it is one part of the car. The Highway Patrol and Vice City
  markings are matched to the game's files by where each one puts the unit number. The other
  six names are a best guess until each is seen in the game. Trial builds.

## New in 0.5.10

- The Focus switch is gone from the main screen. Tried in the game, it did nothing for focus:
  the game puts the meter back to full. A save that was written with it needs no repair.
- Garage: the police Vapid Montagne is confirmed in the game. It arrives as a police car, and
  its siren and lights work. It is no longer marked as a trial build.
- Garage: the '19 Bravado Buffalo is on the Police tab with the game's own police build: the
  siren bar, the police parts and the markings of a patrol car as the game itself put one on
  the street, read from a save in which one was driven. A trial build. No police version of
  this car was offered before.
- Garage: a vehicle that is in the save without being on your vehicle list, such as a patrol
  car a character drove off in, is marked Not owned and is named as a police car when it is
  one. It no longer stops you from adding that model.
- Main screen: the hint of the Garage button showed the number of weapons where it meant the
  number of vehicles. Fixed.

## New in 0.5.9

- The phone buttons on the characters' pictures are smaller.
- Garage: the top of the catalog is one tidy row. The search box now looks like the buttons
  beside it, with a magnifying glass, and the import button and Done stand next to it at the
  same height.

## New in 0.5.8

- Phone: the Phone button is gone from the row on the main screen. Each character now has a
  small round phone button on the lower right corner of their picture, on the main screen and
  on their own page. It opens that character's phone.
- Phone: the two phones are tabs of one screen, Lucia and Jason, with the contacts two to a
  line. A dot on a tab marks a phone with a contact about to be taken off it.

## New in 0.5.7

- Focus: a new switch on the main screen for focus that does not run out. Experimental, and
  untested in the game. It does two things:
  - It stores each character's focus meter far past full (1,000,000 where full is 100), so that
    it takes very long to run out, with no cheat switched on. The game may put it back to full.
  - It unlocks the game's own cheat Unlimited Focus ("Focus never runs out", the reward for 100
    headshot kills) by marking it done the way the game does. You switch the cheat on in the
    game's list of cheats; the game stops saving and trophies while a cheat is on. The switch
    tells you when a save has this cheat already.

## New in 0.5.6

- Garage: copying a vehicle from another save is now a round import button beside the search
  box of the catalog.
- Garage: the '95 Grotti Cheetah is added (194 vehicles). The Progen Emerus is now a plain one
  instead of a special version, and the '70 Vapid Ganado is the one the story gives you. All
  three are built as the cars of a completed save another player passed on. Trial builds.
- Phone: three more contacts have a name (Dardan, Giorgio and Liz).

## New in 0.5.5

- Garage: 50 more cars in the catalog, 193 vehicles in all. Among them the Truffade Thrax, the
  Pegassi Vitello, Tempesta and Toros, the Granforma Zorrusso, the Progen Emerus, the Invetero
  Coquette, the Pfister Comet S2 and Growler, the Grotti Itali RSX and the Annis Elegy.
- These are marked SHARED. No stock build of them is public, so each is built as a car a player
  shared with the open HTOS-web community car library: it comes as that player had it, which
  can include a paint job and mod shop parts. Eighteen are one of the game's special versions,
  such as the Gold Rush Tempesta; the catalog says which. Trial builds: untested in the game.
- Versions that are a reward of a paid edition or subscription are not offered.

## New in 0.5.4

- Garage: a vehicle can be copied from another save. In the catalog, From another save opens a
  second SARC file and lists the vehicles stored in it; a click adds one to the save you are
  editing. The copy is the vehicle as the game stored it: the parts in its record and what is
  fitted to it, which is all a special version or a car from a mod shop is. It gets a new plate
  and is ordered from the phone like any added vehicle. The other save is only read.
  Experimental. A vehicle in use, a boat or an aircraft is left out: store a car in a garage in
  the game and save to copy it. A save takes one of each vehicle.
- Garage: a special version is shown under its own name, such as a rare vehicle found in the
  world, for the 279 special versions the game has. The Elegy with the wide body is recognised.

## New in 0.5.3

- Phone: a new screen, behind the Phone button on the main screen, lists the contacts on Lucia's
  and Jason's phones and can take a contact off a phone. It is meant for a contact the game left
  behind: a character who died can stay on a phone, and the phone goes on suggesting them. The
  contact is stored the way the game stores one it took away itself. Experimental: check in the
  game that the contact stays gone.
- Contacts that are on the save's list of characters who died are shown first and marked. The
  other character cannot be taken off a phone.

## New in 0.5.2

- Garage: the vehicle catalog has a Police tab (it was called Experimental). First on it are the
  game's own police builds, police parts included: the Police Riot, which is the armoured truck
  of the SWAT units, the police Montagne and the Police Maverick. After them come police
  conversions of eleven civilian vehicles, now with the Landstalker XL. A conversion is still a
  guess: the civilian build under the police name, which may arrive plain.
- Versions 0.5.0 and 0.5.1 showed only the police Montagne on that tab, by mistake. The
  conversions that 0.4.1 offered are back.
- Two more vehicles can be added: the Declasse Ambulance and the Dundreary Landstalker XL.
- Licence plates are shown in the 8 places a plate has. A personal vehicle's plate is typed
  straight into them, and Centre puts a shorter text in the middle. Whatever is typed is stored
  as exactly 8 bytes: capitals, digits and spaces, a shorter text followed by spaces. An empty
  plate is not written: the stored one stays.

## New in 0.5.1

- Garage: the licence plate of a personal vehicle (one that is in use) can be changed: up to 8
  capitals, digits and spaces. Before, those vehicles showed no plate at all. Experimental: check
  in the game that the new plate shows.
- Plates of stored vehicles are still shown only: the game writes its own plate on a vehicle it
  delivers from the list.

## New in 0.5.0

- An info button at the top right of the start screen shows the version and opens About, with
  Check for updates. When the site has a newer version, Update downloads it, checks its SHA-256
  and puts it in the program's place; Restart then starts the new version.
- The check is never made on its own: Neon Tide connects only when you press Check for updates
  or Update, and only to neontidevi.netlify.app.

## New in 0.4.1

- Garage: an Experimental tab in the vehicle catalog with police versions of eleven vehicles.
  They are untested in the game: one may arrive as a police car, as a plain car, or not at all.
  A vehicle that does not arrive can be taken out again with Remove.

## New in 0.4.0

- Garage: Remove takes a vehicle out of the save, with its parts, paint and whatever is in its
  trunk. It also clears entries that have no vehicle behind them ("NO VEHICLE"). Experimental:
  not confirmed in the game yet, so keep the backup the tool makes.

## New in 0.3.3

- The Boats filter is gone from the vehicle catalog: boats cannot be delivered, so none are offered.

## New in 0.3.2

- The Get started guide shows a picture of the console instead of a drawing.

## New in 0.3.1

- Meds are filled with a round pill button beside the Lucia and Jason switch in the Armory.
- A neater Professional icon.

## New in 0.3.0

- A tidier main screen: Stats and Skills are one switch, and the buttons are grouped, with Garage
  and Armory set apart.
- Meds moved into the Armory, next to the ammunition.

## New in 0.2.9

- Clearer wording in the guide and in the messages: only the game's own SARC file opens. A file
  packaged, shared or converted by a save service (a `.nsav`, for example) does not.

## New in 0.2.8

- The Get started guide now uses animated drawings in place of screenshots.

## New in 0.2.7

- Start screen: a Get started guide walks through getting your save off the PS5 with NinjaSaves,
  editing it and sending it back, one step at a time. It also explains why a
  shared `.nsav` file cannot be used.

## New in 0.2.6

- Garage: added vehicles can now be ordered from the phone. Each one is written as a complete
  vehicle (stock parts, full tank, its own plate) beside your current street vehicle. Vehicles
  added with 0.2.5 or older had no vehicle behind them and could not be delivered; they show as
  "No vehicle".
- 139 vehicles can be added: 121 land vehicles and 18 aircraft. An aircraft is listed on the phone
  as "Flying ...". Boats cannot be delivered and are no longer offered. One of each model.
- Special versions, police builds and liveries are no longer offered: they cannot be built yet.
- Your save needs one vehicle that is out of a garage; new ones are placed beside it.

## New in 0.2.5

- Garage: a vehicle you add can be selected like any other. Its panel shows the picture, lets you
  pick its version (standard, police or taxi build, special version, livery) and has a Remove
  button. Clicking it in the list no longer removes it.
- Vehicles that are on your list but not delivered yet can be selected too.

## New in 0.2.4

- Garage: a Police filter in the vehicle catalog adds the police build of 30 vehicles. Taxi and
  lifeguard builds are under a vehicle's special versions. The game chooses which department's
  markings a police vehicle wears; they cannot be picked.

## New in 0.2.3

- Backups and decrypted copies are kept in a `NeonTide files` folder next to the program. Nothing
  is written beside your save any more, so a save manager's folder stays as it left it.
- The saves list finds your Documents folder wherever Windows has it, and also looks in folders
  you opened a save from before.

## New in 0.2.2

- Start screen: the four most recent saves are shown in a panel on the right.

## New in 0.2.1

- Start screen: lists the SARC files NinjaSaves has unpacked on this PC, explains what to do with a
  `.nsav` package, and has a button to the instructions and FAQ.

## New in 0.2.0

- Garage: add vehicles to the list ScooterBros delivers from, from a picture catalog, including
  aircraft, boats, emergency and military vehicles and the game's special versions.
- Armory: view both characters' weapons, set ammunition per kind of weapon, and copy a weapon
  from one character to the other.

