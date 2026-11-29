# Neon Tide — GTA VI save editor

Edits GTA VI PS5 save files (SARC / ASAV v1) on Windows. One `.exe`, no installer.
Free and open source (GPL-3.0-or-later): <https://github.com/NeonTideVI/neon-tide>.
If someone charged you for it, you can get the same program free from the site.

Unofficial, fan-made tool. Not made or endorsed by Rockstar Games or Take-Two Interactive.

{{CHANGES}}

## Requirements

- Windows 10 or 11, 64-bit. It does not run on 32-bit Windows or on Windows 7/8.
- A graphics driver with OpenGL 2.0 or newer. Any normal PC has this; a virtual
  machine or a remote-desktop session without graphics drivers may not.
- A screen of at least 1040 x 700 after display scaling.
- Nothing to install: no runtime, no extra DLLs.

## How to use

1. Get the game's own save file off your PS5 with a save tool: GarlicSaves (its PS5 tool,
   <https://garlicsaves.com>) or NinjaSaves. With NinjaSaves: import your save and open it for
   editing, which unpacks it on your PC. Neon Tide opens only the SARC
   file the game itself wrote. A file a save service has packaged, shared or converted (a `.nsav`,
   for example) will not open, whatever it is called.
2. Open `NeonTide.exe` and pick the save from the list on the start screen, or open its SARC file
   yourself (a file named like `SARC0000`, without an extension). Then make your edits.
3. Write the save and copy it back to your PS5.

**Keep a backup of your original save.** Editing saves is at your own risk.

## Verify before you run

Do not take "it is clean" on trust. Check it. The source code is public, so you can also read it
and build the program yourself: <https://github.com/NeonTideVI/neon-tide>.

### 1. Check the file hash

```powershell
Get-FileHash .\NeonTide.exe -Algorithm SHA256
```

It must be exactly:

```
{{SHA256}}
```

A different hash means the file is not the one that was released. Do not run it.

### 2. Check it on VirusTotal

Search the hash above on <https://www.virustotal.com>. If the file was scanned
before, the report opens without an upload.

A few heuristic detections out of about 70 engines are common for small unsigned
Rust programs and for save editors. Detections by the large engines, or engines
that agree on a named threat, are a reason not to run the file.

Windows SmartScreen shows "Windows protected your PC" for unsigned programs it has
not seen often. That message is about the missing signature, not about a detection.

### 3. What the program does

- **Network: only when you ask.** On its own it never opens a connection. It does not check
  licences, send statistics or upload saves. The one exception is About, behind the info button
  on the start screen: **Check for updates** fetches `latest.txt` from the newest release on
  GitHub (`github.com/NeonTideVI/neon-tide/releases`, which hands the file over from GitHub's own
  download host), and **Update** downloads the release zip named there from the same place, checks the
  exe in it against the published SHA-256 and puts it in the program's place. The exe that was
  running is kept as `NeonTide.old.exe` until the next start. Those two requests send nothing
  about you or your saves; like any web request they show GitHub your IP address, and
  they name the program's version. The "Instructions and FAQ" button asks Windows to open a web
  page in your browser. You can confirm the rest by running it with the network unplugged or
  behind a firewall: everything but the update check works. (The import list shows
  `winhttp.dll`, which the update check uses, and Windows' socket library `ws2_32.dll`: every
  program built with this Rust toolchain lists that one, including an empty one.)
- **Files it reads:** the save you open, Windows' own fonts, an optional `assets` folder next to
  the program, and, to list your saves, the folder names and the first 368 bytes of each SARC file
  under `Documents\NinjaSaves\Workspaces` and under folders you opened a save from before.
- **Files it writes:** the save you write, and a `NeonTide files` folder next to the program
  holding a decrypted `.jsav` copy, a backup of any file it overwrites, and a list of the folders
  you opened saves from. If that place is read-only, the folder is made in your local application
  data instead. Nothing else, and nothing beside your save.
- **No installer, no background service, no autostart.**

## Licences and credits

- Neon Tide itself: free software under the GNU General Public License v3.0 or later, see
  `LICENSE.txt`. The source code is at <https://github.com/NeonTideVI/neon-tide>.
- Vehicle pictures: most from the GTA Wiki (<https://gta.wiki>), CC BY-NC-SA 3.0; the rest from the
  sources listed per picture in `VEHICLE-PICTURE-CREDITS.txt`.
- Weapon pictures: GTABase.com (<https://www.gtabase.com>), used with their permission for Neon
  Tide; each picture carries their credit. Not under the GPL. See `WEAPON-PICTURE-CREDITS.txt`.
- Ammunition icons: game-icons.net (<https://game-icons.net>), CC BY 3.0; authors per icon in
  `ICON-CREDITS.txt`.
- Police paint jobs: their ids as listed by GTA VI Explorer (<https://six.mics.dev>); which
  department each belongs to is worked out from the GTA Wiki's pictures and descriptions.
- Open-source libraries and data: see `THIRD-PARTY-LICENSES.txt`.
