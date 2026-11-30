#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod builds;
mod codec;
mod fog;
mod garments;
mod outfit_presets;
mod presets;
mod save;
mod share;
mod ui;
mod update;
mod vehicles;
mod weapons;

use std::path::PathBuf;

/// Whatever is typed, a plate is 8 bytes of capitals, digits and spaces: checked on text that is
/// too long, too short, in lower case, and with characters no plate has.
/// The self-tests' way to write a save: as the game's SARC file, modelled on `raw`, or, when
/// `raw` is a save a service already unlocked (it starts with JSAV), as the document itself.
fn lock(jsav: &[u8], raw: &[u8]) -> Result<Vec<u8>, String> {
    if raw.starts_with(b"JSAV") {
        return Ok(jsav.to_vec());
    }
    codec::encrypt(jsav, raw)
}

/// The counterpart of `lock`: the document inside a SARC file, or an unlocked save as it is.
fn unlock(bytes: &[u8]) -> Result<codec::Decrypted, String> {
    if bytes.starts_with(b"JSAV") {
        return Ok(codec::Decrypted { jsav: bytes.to_vec(), title: String::new(), slot: String::new(), intact: true });
    }
    codec::decrypt(bytes)
}

fn plate_selftest() -> Result<(), String> {
    let stored = [
        ("", "        "),
        ("a", "A       "),
        ("ab-12", "AB12    "),
        ("neon tide", "NEON TID"),
        ("ABCDEFGHIJ", "ABCDEFGH"),
        (" xy 123 ", " XY 123 "),
        ("héllo wörld", "HLLO WRL"),
        ("12345678", "12345678"),
        ("a\tb\nc", "ABC     "),
        ("БОБ ru", " RU     "),
        ("🚓cop🚓", "COP     "),
    ];
    for (typed, want) in stored {
        let (clean, bytes) = (save::clean_plate(typed), save::plate_bytes(typed));
        let plain = bytes.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b' ');
        if bytes.len() != save::PLATE_LEN || bytes != want.as_bytes() || !plain || clean.len() > save::PLATE_LEN || !clean.is_ascii() {
            return Err(format!("plate {typed:?} is stored as {:?}, not {want:?}", String::from_utf8_lossy(&bytes)));
        }
    }
    let centred = [("NEON", "  NEON"), ("neon", "  NEON"), ("AB1 2C3", "AB1 2C3"), (" xy 123 ", " XY 123"), ("ABCDEFGH", "ABCDEFGH"), ("  A", "   A"), ("AB", "   AB"), ("", "")];
    for (typed, want) in centred {
        let got = save::centre_plate(typed);
        if got != want || got.len() > save::PLATE_LEN {
            return Err(format!("plate {typed:?} is centred as {got:?}, not {want:?}"));
        }
    }
    let blank = [("", true), ("   ", true), ("-", true), (" a ", false), ("0", false)];
    if let Some(bad) = blank.iter().find(|(typed, want)| save::blank_plate(typed) != *want) {
        return Err(format!("blank plate check is wrong for {bad:?}"));
    }
    println!("plates: {} typed texts each stored as {} bytes, {} centred", stored.len(), save::PLATE_LEN, centred.len());
    Ok(())
}

/// `--selftest <SARC>`: exercise the codec and the editing without opening a window. The SARC file
/// may also be one a save service already unlocked (GarlicSaves), which is then tested as it is.
fn selftest(path: &str, dump: Option<&String>) -> Result<(), String> {
    plate_selftest()?;
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    let dec = unlock(&raw)?;
    println!("title={:?} slot={} intact={} jsav={} bytes", dec.title, dec.slot, dec.intact, dec.jsav.len());
    let doc = save::Save::parse(dec.jsav.clone())?;
    println!("stored: {:?}", doc.stored());
    println!("money: {}", doc.money_summary());
    println!("criminal profile (level, progress): lucia={:?} jason={:?}", doc.profile(0), doc.profile(1));
    println!("warnings={:?}", doc.warnings);
    let unchanged = doc.with_edits(doc.stored())?;
    println!("unchanged rebuild identical: {}", unchanged == dec.jsav);
    if let Some(at) = unchanged.iter().zip(&dec.jsav).position(|(x, y)| x != y) {
        let show = |b: &[u8]| String::from_utf8_lossy(&b[at.saturating_sub(80)..(at + 80).min(b.len())]).into_owned();
        println!(
            "  first difference at byte {at} (lengths {} and {}):
  was: {}
  now: {}",
            dec.jsav.len(),
            unchanged.len(),
            show(&dec.jsav),
            show(&unchanged)
        );
    }

    let mut a = doc.stored().clone();
    a.levels = [[0, 1, 2], [3, 2, 1]];
    a.cash = [5_000, 20_000];
    a.lean = true;
    // Ammunition: every type to a full load, the ones the characters have none of included.
    for c in 0..2 {
        if doc.has_arsenal(c) {
            for (kind, full) in weapons::AMMO.iter().enumerate() {
                if doc.stored().ammo[c][kind] > 0 || doc.can_add_ammo(c) {
                    a.ammo[c][kind] = full.2;
                }
            }
        }
    }
    // Weapons: each character gets every weapon only the other one has.
    for c in 0..2 {
        a.given.extend(doc.weapons(1 - c).iter().filter(|w| w.can_give).map(|w| (c, w.spec)));
    }
    a.given.sort();
    a.given.dedup();
    let armory = |d: &save::Save| (0..2).map(|c| d.weapons(c).iter().map(|w| w.name.clone()).collect::<Vec<_>>()).collect::<Vec<_>>();
    println!("armory: lucia {} weapons, jason {} weapons; giving {:?}", doc.weapons(0).len(), doc.weapons(1).len(), a.given.len());
    a.professional = true;
    a.relationship = 1;
    a.reveal_map = true;
    a.max_stats = true;
    a.meds = true;
    a.skills = true;
    println!("skills: lucia={:?} jason={:?} armour: lucia={:?} jason={:?}", doc.skills(0), doc.skills(1), doc.armour(0), doc.armour(1));
    catalog_weapon_selftest(&doc, &raw)?;
    armour_selftest(&dec.jsav)?;
    wardrobe_selftest(&doc)?;
    finish_selftest(&doc)?;
    println!("meds: lucia={:?} jason={:?}", doc.meds(0), doc.meds(1));
    let bars = |d: &save::Save| (0..2).map(|c| d.stat_bars(c).map(|s| (s.core, s.special))).collect::<Vec<_>>();
    println!("stat bars: {:?} health {:?}", bars(&doc), doc.health());
    println!("map: {:?} known cells {}", doc.map().map(|m| (m.cells, m.named, m.addable)), fog::known_cells().len());
    let garage = doc.vehicles();
    println!("vehicles: {:?}", garage.iter().zip(&doc.stored().plates).map(|(v, p)| format!("{} [{}]{}", v.name, p, if v.in_use { " in use" } else { "" })).collect::<Vec<_>>());
    if let Some(i) = garage.iter().position(|v| v.plate_editable) {
        a.plates[i] = "NEON 01".to_string();
    }
    // And the plate of a personal vehicle, which sits before two more sections of its record.
    println!(
        "plates that can be typed over: {:?}",
        garage.iter().zip(&doc.stored().plates).filter(|(v, _)| v.plate_writable).map(|(v, p)| format!("{} [{}]", v.name, p)).collect::<Vec<_>>()
    );
    let personal = garage.iter().position(|v| v.plate_writable);
    if let Some(i) = personal {
        a.plates[i] = "XY4  56Z".to_string();
    }
    if let Some(i) = garage.iter().rposition(|v| v.model_editable) {
        a.models[i] = vehicles::MODELS.iter().find(|m| m.id == "banshee").map_or(a.models[i], |m| m.hash);
    }
    println!("model changes offered for {} of {} vehicles", garage.iter().filter(|v| v.model_editable).count(), garage.len());
    // Removing: the last vehicle and every row without a vehicle go, and the rest reads back as it was.
    {
        let mut r = doc.stored().clone();
        let last = (0..garage.len()).rev().find(|&i| doc.vehicle_guid(i).is_some());
        r.removed = last.and_then(|i| doc.vehicle_guid(i)).into_iter().chain((0..doc.pending().len()).filter_map(|n| doc.pending_guid(n))).collect();
        if !r.removed.is_empty() {
            let out = doc.with_edits(&r)?;
            let again = save::Save::parse(out.clone())?;
            let names = |d: &save::Save| d.vehicles().iter().map(|v| v.name.clone()).collect::<Vec<_>>();
            let mut expected = names(&doc);
            let mut plates = doc.stored().plates.clone();
            if let Some(i) = last {
                expected.remove(i);
                plates.remove(i);
            }
            if names(&again) != expected || again.stored().plates != plates || !again.pending().is_empty() {
                return Err(format!("removed vehicles did not read back: {:?}, {} without a record", names(&again), again.pending().len()));
            }
            let mut same = again.stored().clone();
            let mut before = doc.stored().clone();
            (same.plates, same.models, before.plates, before.models) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            if same != before {
                return Err("removing a vehicle changed something else".into());
            }
            println!("removed {} vehicle rows: {} vehicles left, room {:?}", r.removed.len(), again.vehicles().len(), again.garage_room());
            if let Some(path) = dump {
                std::fs::write(format!("{path}.removed.jsav"), &out).map_err(|e| e.to_string())?;
                std::fs::write(format!("{path}.original.jsav"), doc.with_edits(doc.stored())?).map_err(|e| e.to_string())?;
            }
        }
    }
    donor_selftest(&doc, &raw, None)?;
    police_selftest(&doc, &raw)?;
    // New vehicles: one of each kind that is not a road car, as far as the list has room.
    println!("vehicle list: room for {:?} more, {} not delivered yet", doc.garage_room(), doc.pending().len());
    let kinds = ["Plane", "Helicopter", "Emergency", "Military", "Boat"];
    a.added = kinds
        .iter()
        .filter_map(|k| vehicles::MODELS.iter().find(|m| m.class == *k && m.addable() && !doc.owns_model(m.hash)))
        .map(|m| save::NewVehicle { model: m.hash, look: None, saved: None })
        .take(doc.garage_room().unwrap_or(0))
        .collect();
    // And cars built as a player shared them: a plain one and one that is a special version.
    let shared = |special: bool| builds::BUILDS.iter().find(|b| b.donor && (b.preset != 0) == special && !doc.owns_model(b.model) && presets::named(b.preset).is_some() == special);
    for b in [shared(false), shared(true)].into_iter().flatten() {
        if a.added.len() < doc.garage_room().unwrap_or(0) {
            a.added.push(save::NewVehicle { model: b.model, look: None, saved: None });
        }
    }
    println!("shared cars: {} builds, {} special versions", builds::BUILDS.iter().filter(|b| b.donor).count(), builds::BUILDS.iter().filter(|b| b.donor && b.preset != 0).count());
    // And one of each model with a known livery or kit, wearing it.
    // And some with a special look: a named preset, and every livery and kit seen in a save.
    let room = doc.garage_room().unwrap_or(0);
    let looks: Vec<_> = vehicles::MODELS.iter().flat_map(|m| doc.looks(m.hash).into_iter().map(move |l| (m, l))).collect();
    println!("special looks offered: {} for {} models", looks.len(), vehicles::MODELS.iter().filter(|m| !doc.looks(m.hash).is_empty()).count());
    let presets = looks.iter().filter(|(_, l)| matches!(l.0, save::Look::Preset(_))).take(3);
    let items = looks.iter().filter(|(_, l)| !matches!(l.0, save::Look::Preset(_)));
    for (m, (look, name, _)) in presets.chain(items) {
        if a.added.len() < room && !doc.owns_model(m.hash) && !a.added.iter().any(|v| v.model == m.hash) && a.added.iter().filter(|v| v.look.is_some()).count() < 2 {
            println!("  with look: {} / {name} {look:?}", m.id);
            a.added.push(save::NewVehicle { model: m.hash, look: Some(*look), saved: None });
        }
    }
    a.bank = [doc.account(save::CHECKING).capacity, (doc.stored().bank[1] - 250_000).max(0)];
    let mut b = doc.stored().clone();
    b.levels = [[3; 3]; 2];
    b.cash = [0, 1];
    b.bank = [(b.bank[0] - 150_000).max(0), doc.account(save::SAVINGS).capacity];
    let mut c = doc.stored().clone();
    // A short plate typed loosely (lower case, and a character no plate has) is still 8 bytes in
    // the save; an empty one leaves the stored plate alone.
    if let Some(i) = personal {
        b.plates[i] = "ab-12".to_string();
        c.plates[i] = "  ".to_string();
    }
    println!("skull possible: {} overfull: {}", doc.can_overdrive(), doc.overfull());
    if doc.can_overdrive() {
        c.bank[0] = save::OVERDRIVE;
        // The skull amount must read back, and a later ordinary edit must empty the stacks again.
        let mut first = c.clone();
        first.restack = doc.overfull();
        let over = save::Save::parse(doc.with_edits(&first)?)?;
        println!("skull: {:?} in stacks, read back {}", doc.stacks(save::OVERDRIVE), over.stored().bank[0]);
        let mut down = over.stored().clone();
        down.bank[0] = 1_000;
        let low = save::Save::parse(over.with_edits(&down)?)?;
        if over.stored().bank[0] != save::OVERDRIVE || over.overfull() || low.stored().bank[0] != 1_000 || !low.warnings.is_empty() {
            return Err(format!("skull amount did not read back: {} then {}", over.stored().bank[0], low.stored().bank[0]));
        }
    }
    if doc.overfull() {
        let mut r = doc.stored().clone();
        r.restack = true;
        let fixed = save::Save::parse(doc.with_edits(&r)?)?;
        println!("restack: {} -> {} overfull {}", doc.stored().bank[0], fixed.stored().bank[0], fixed.overfull());
        if fixed.overfull() || fixed.stored().bank[0] != doc.stored().bank[0] {
            return Err("an overfull box was not restacked".into());
        }
    }
    for target in [a, b, c] {
        let mut want = target.clone();
        want.lean = false;
        want.given.clear();
        want.professional = false;
        want.reveal_map = false;
        want.max_stats = false;
        want.restack = false;
        want.meds = false;
        want.skills = false;
        want.added.clear();

        // A plate reads back as it is stored: cleaned, or the old one when nothing was typed.
        for (i, plate) in want.plates.iter_mut().enumerate() {
            *plate = if save::blank_plate(plate) { doc.stored().plates[i].clone() } else { save::clean_plate(plate).trim_end().to_string() };
        }
        // Above the boxes' limit only the skull amount or the stored balance is kept.
        if want.bank[0] != save::OVERDRIVE && want.bank[0] != doc.stored().bank[0] {
            want.bank[0] = want.bank[0].min(doc.account(save::CHECKING).capacity);
        }
        if !doc.has_wallet(0) {
            want.cash[0] = 0;
        }
        if !doc.has_wallet(1) {
            want.cash[1] = 0;
        }
        for k in 0..2 {
            if !doc.account(k).editable {
                want.bank[k] = doc.stored().bank[k];
            }
        }
        let edited = doc.with_edits(&target)?;
        if let Some(out) = dump {
            // A dump name containing "skull" keeps the skull edit instead of the first one.
            if !std::path::Path::new(out).exists() && (!out.contains("skull") || target.bank[0] == save::OVERDRIVE) {
                std::fs::write(out, &edited).map_err(|e| e.to_string())?;
            }
        }
        let sarc = lock(&edited, &raw)?;
        let back = unlock(&sarc)?;
        let again = save::Save::parse(back.jsav)?;
        println!("set {:?}\n  -> sarc {} bytes intact={} warnings={:?}", target, sarc.len(), back.intact, again.warnings);
        println!("  -> money: {}", again.money_summary());
        println!("  -> calories: {:?} {:?} relationship score {:?}", again.calories(0), again.calories(1), again.relationship_score());
        println!("  -> map: {:?}", again.map().map(|m| (m.cells, m.named, m.addable)));
        println!("  -> stat bars: {:?} health {:?}", bars(&again), again.health());
        // Every plate is still exactly its 8 bytes, in a record of the length it had: a changed
        // one holds the typed text followed by spaces, an untouched one its bytes as they were.
        for i in 0..doc.vehicles().len() {
            let (Some(before), Some(after)) = (doc.plate_record(i), again.plate_record(i)) else { continue };
            let typed = &target.plates[i];
            let kept = save::blank_plate(typed) || save::clean_plate(typed).trim_end() == doc.stored().plates[i];
            let expected = if kept { before.1 } else { save::plate_bytes(typed) };
            if after.0 != before.0 || after.1 != expected {
                return Err(format!(
                    "plate {i} is not stored as its 8 bytes: {:?} in a record of {} bytes (was {:?} in {})",
                    String::from_utf8_lossy(&after.1),
                    after.0,
                    String::from_utf8_lossy(&before.1),
                    before.0
                ));
            }
        }
        if let Some(i) = personal {
            println!("  -> personal plate: typed {:?}, stored {:?}", target.plates[i], again.plate_record(i).map(|r| String::from_utf8_lossy(&r.1).into_owned()));
        }
        // The special ability meter: filled to 100 by the Stats option and never lowered (a save
        // written by 0.5.7 to 0.5.9 may hold more); without the option it stays as it was.
        let meters = |d: &save::Save| (0..2).map(|ch| d.stat_bars(ch).map(|s| s.special)).collect::<Vec<_>>();
        let meter_ok = meters(&doc).iter().zip(meters(&again)).all(|(was, now)| match (*was, now) {
            (Some(w), Some(m)) if target.max_stats => m == w.max(100),
            (w, m) => w == m,
        });
        if !meter_ok {
            return Err(format!("the special ability meter did not read back: {:?}", meters(&again)));
        }
        if target.max_stats && again.stats_below_max() {
            return Err("stat bars were not raised".into());
        }
        if !target.max_stats && (bars(&again) != bars(&doc) || again.health() != doc.health()) {
            return Err("stat bars changed without being asked".into());
        }
        if let (Some(before), Some(after)) = (doc.map(), again.map()) {
            let expected = if target.reveal_map { before.cells + before.addable } else { before.cells };
            // The tool never fills the whole map itself; a save that already had it all keeps it.
            let past_max = after.cells > fog::MAX_CELLS && after.cells != before.cells;
            if after.cells != expected || after.named != before.named || past_max || (target.reveal_map && after.addable != 0) {
                return Err(format!("map did not read back: {} cells, {} named", after.cells, after.named));
            }
        }
        // Added vehicles must read back as vehicles with a record, after the ones the save had,
        // each with a plate; nothing may be left without a record.
        let cars = |d: &save::Save| d.vehicles().iter().map(|v| v.name.clone()).collect::<Vec<_>>();
        let mut expected = cars(&doc);
        expected.extend(target.added.iter().map(save::new_vehicle_name));
        let added = &again.vehicles()[doc.vehicles().len().min(again.vehicles().len())..];
        let had = doc.vehicles().len().min(expected.len());
        if cars(&again).len() != expected.len()
            || cars(&again)[had..] != expected[had..]
            || !target.added.iter().all(|v| again.owns_model(v.model))
            || added.iter().any(|v| !v.plate_editable)
            || again.pending().len() != doc.pending().len()
            || again.garage_room() != doc.garage_room().map(|r| r - target.added.len())
        {
            return Err(format!("added vehicles did not read back: {:?}, room {:?}", cars(&again), again.garage_room()));
        }
        if !target.added.is_empty() {
            println!("  -> added vehicles: {:?} named {:?}, room left {:?}", &cars(&again)[doc.vehicles().len()..], doc.phone_names(&target.added), again.garage_room());
            // TRIAL: each new vehicle has exactly the registration, wear and trunk rows under it.
            let builds = again.saved_builds()?;
            for new in target.added.iter().filter(|v| v.saved.is_none()) {
                let (Some(model), Some(stock)) = (vehicles::model(new.model), builds::find(new.model)) else { continue };
                let want: Vec<(u32, u32, bool)> = save::vehicle_basics(model, stock.air);
                let got: Vec<(u32, u32, bool)> = builds.iter().filter(|b| b.model == new.model).flat_map(|b| b.fitted_rows()).collect();
                if got != want {
                    return Err(format!("the {}'s registration, wear and trunk rows did not read back: {} of {}", model.name, got.len(), want.len()));
                }
            }
            if save::VEHICLE_BASICS {
                println!("  -> new vehicles carry their registration, wear and trunk rows");
            }
            // No added vehicle may carry the omitted part.
            let tracked: Vec<String> = builds
                .iter()
                .filter(|b| target.added.iter().any(|v| v.model == b.model && v.saved.is_none()) && b.part_hashes().any(|p| p == save::OMITTED_PART))
                .map(|b| b.name())
                .collect();
            if !tracked.is_empty() {
                return Err(format!("added vehicles carry the omitted part: {tracked:?}"));
            }
            println!("  -> no added vehicle carries the omitted part");
        } // Given weapons must read back on the character who got them, after the ones they had.
        for c in 0..2 {
            let mut expected = armory(&doc)[c].clone();
            expected.extend(target.given.iter().filter(|g| g.0 == c).filter_map(|g| doc.weapons(1 - c).into_iter().find(|w| w.spec == g.1)).map(|w| w.name));
            if armory(&again)[c] != expected {
                return Err(format!("weapons did not read back for {}: {:?}", save::CHARACTERS[c], armory(&again)[c]));
            }
        }
        if !target.given.is_empty() {
            println!("  -> armory: lucia {} weapons, jason {} weapons, ammo {:?}", again.weapons(0).len(), again.weapons(1).len(), again.stored().ammo);
        } // Vehicles that were added are now part of the garage, with their own plates.
        let had = want.plates.len();
        want.plates.extend(again.stored().plates.iter().skip(had).cloned());
        want.models.extend(again.stored().models.iter().skip(had).copied());
        if again.stored() != &want {
            return Err(format!("values did not read back: {:?}", again.stored()));
        }
    }
    Ok(())
}

/// A vehicle copied out of a save must go back in as it was. Each vehicle that can be copied is
/// taken out of the save and put back from its copy: the save must then read back with the same
/// vehicles under the same names, and the copy read out of it again must equal the first one
/// (record, parts, row values and everything fitted), plate aside. With `out`, the save without
/// the first such vehicle is written there as a SARC file, to try a copy on by hand.
fn donor_selftest(doc: &save::Save, raw: &[u8], out: Option<&String>) -> Result<(), String> {
    let builds = doc.saved_builds()?;
    println!("vehicles that can be copied: {} of {}: {:?}", builds.len(), doc.vehicles().len(), builds.iter().map(|b| format!("{} [{}]", b.name(), b.about())).collect::<Vec<_>>());
    if let Some(b) = builds.iter().find(|b| doc.copy_blocked(b).is_none()) {
        return Err(format!("{} is offered to the save it is already in", b.name()));
    }
    let names = |d: &save::Save| {
        let mut all: Vec<String> = d.vehicles().iter().map(|v| v.name.clone()).collect();
        all.sort();
        all
    };
    let (mut tried, mut written) = (0, false);
    for build in &builds {
        let Some(i) = doc.stored().models.iter().position(|m| *m == build.model) else { continue };
        let Some(guid) = doc.vehicle_guid(i) else { continue };
        let mut gone = doc.stored().clone();
        gone.removed = vec![guid];
        let without_jsav = doc.with_edits(&gone)?;
        let without = save::Save::parse(without_jsav.clone())?;
        // A second vehicle under the same name in the list (two Elegys) keeps the copy out.
        if without.copy_blocked(build).is_some() || without.garage_room().unwrap_or(0) == 0 {
            continue;
        }
        if let (Some(path), false) = (out, written) {
            std::fs::write(path, lock(&without_jsav, raw)?).map_err(|e| e.to_string())?;
            written = true;
            println!("  wrote the save without {} to {path}", build.name());
        }
        let mut add = without.stored().clone();
        add.added = vec![save::NewVehicle { model: build.model, look: None, saved: Some(std::sync::Arc::new(build.clone())) }];
        let back = unlock(&lock(&without.with_edits(&add)?, raw)?)?;
        let again = save::Save::parse(back.jsav)?;
        let copies = again.saved_builds()?;
        if !back.intact || again.warnings != doc.warnings || names(&again) != names(doc) || !copies.contains(build) || copies.len() != builds.len() {
            let other = copies.iter().find(|c| c.model == build.model);
            return Err(format!(
                "{} did not read back as it was copied: {:?} (before {:?}), {} of {} copies, copy found {}, same {}, warnings {:?}",
                build.name(),
                names(&again),
                names(doc),
                copies.len(),
                builds.len(),
                other.is_some(),
                other == Some(build),
                again.warnings
            ));
        }
        if again.vehicles().last().map(|v| v.name.clone()) != Some(build.name()) || again.pending().len() != doc.pending().len() || again.garage_room() != doc.garage_room() {
            return Err(format!("{} was not added as a vehicle with a record", build.name()));
        }
        tried += 1;
    }
    println!("copied back in: {tried} of {}", builds.len());
    Ok(())
}

/// The item the row of a model's police build must name: the police spec's own item for the
/// models the game is known to list under it, and the civilian car's item for every other one.
/// Worked out here from the names, apart from `save::police_row_item`.
fn police_item(m: &vehicles::Model) -> Result<u32, String> {
    let seen = save::POLICE_ITEM_SEEN.contains(&m.id);
    let civilian = builds::find(m.hash).ok_or("A police build is offered for a model without a build.")?.item;
    let police = save::joaat(&format!("vehiclespec_{}_police_spec_item", m.id));
    if !seen && civilian == police {
        return Err(format!("the civilian {} is listed under a police item", m.name));
    }
    Ok(if seen { police } else { civilian })
}

/// A police build with the game's own police parts must be offered, go into the save as those
/// parts under the police spec, and read back as a vehicle with a record under its police name.
fn police_selftest(doc: &save::Save, raw: &[u8]) -> Result<(), String> {
    let known: Vec<_> = vehicles::MODELS.iter().filter(|m| save::police_known(m.hash)).collect();
    println!(
        "police builds with the game's own parts: {:?}",
        known.iter().map(|m| format!("{} ({} parts)", m.name, builds::police(m.hash).map_or(0, |p| p.len()))).collect::<Vec<_>>()
    );
    for m in known {
        if doc.looks(m.hash).is_empty() {
            return Err(format!("the police build of the {} is not offered", m.name));
        }
        if doc.owns_model(m.hash) || doc.garage_room().unwrap_or(0) == 0 {
            println!("  {}: not added (owned already, or no room)", m.name);
            continue;
        }
        // Every version offered: the build as read, and each department's markings. The paint job
        // chosen must be the only one of the model's in the record, in the place of the first.
        let all = builds::markings(m.hash);
        let name = format!("{} (police)", m.name);
        let captured = builds::police(m.hash).ok_or("Missing captured police parts.")?;
        let item = police_item(m)?;
        for (look, label, _) in doc.looks(m.hash) {
            if look == save::Look::PoliceParts {
                continue;
            }
            let mut e = doc.stored().clone();
            e.added = vec![save::NewVehicle { model: m.hash, look: Some(look), saved: None }];
            let back = unlock(&lock(&doc.with_edits(&e)?, raw)?)?;
            let again = save::Save::parse(back.jsav)?;
            let copies = again.saved_builds()?;
            let built: Vec<_> = copies.iter().filter(|b| b.model == m.hash && b.name() == name).collect();
            let chosen = match look {
                save::Look::Police(n) => all.get(n),
                _ => all.first(),
            };
            let mut expected = captured.to_vec();
            if let (Some(original), Some(marking)) = (all.first(), chosen) {
                let paint = expected.iter_mut().find(|p| **p == original.paint).ok_or("Missing captured paint job.")?;
                *paint = marking.paint;
                if marking.bare_roof {
                    let roof = expected.iter().position(|&p| p == builds::ROOF_BAR).ok_or("Missing captured roof bar.")?;
                    expected.remove(roof);
                }
            }
            // The tool never writes the omitted part.
            expected.retain(|&p| p != save::OMITTED_PART);
            let parts = expected.len();
            let sound = built.len() == 1 && built[0].inventory_item() == item && built[0].part_hashes().eq(expected);
            if !back.intact || again.warnings != doc.warnings || again.vehicles().last().map(|v| v.name.clone()) != Some(name.clone()) || !sound || !again.owns_model(m.hash) {
                return Err(format!("the {name} as {label} did not read back as it was built ({} such vehicles, {parts} parts expected)", built.len()));
            }
            println!("  {name} / {label}: {parts} parts{}, reads back as a vehicle with a record", chosen.map_or(String::new(), |c| format!(", paint job {:08x}", c.paint)));
        }
        // The police parts on the normal spec, with the rows of `save::added_rows`.
        if let Some(stock) = builds::find(m.hash).filter(|_| doc.looks(m.hash).iter().any(|l| l.0 == save::Look::PoliceParts)) {
            let mut e = doc.stored().clone();
            e.added = vec![save::NewVehicle { model: m.hash, look: Some(save::Look::PoliceParts), saved: None }];
            let back = unlock(&lock(&doc.with_edits(&e)?, raw)?)?;
            let again = save::Save::parse(back.jsav)?;
            let copies = again.saved_builds()?;
            let built: Vec<_> = copies
                .iter()
                .filter(|b| b.model == m.hash && b.spec() == stock.spec && b.part_hashes().eq(captured.iter().copied().filter(|&p| p != save::OMITTED_PART)))
                .collect();
            let rows = save::added_rows(m, Some(save::Look::PoliceParts), stock.air);
            // A model with rows in MOD_ROWS also gets a record number and a serial of its own.
            let gamelike = builds::mod_rows(m.hash).is_none() || (built.len() == 1 && built[0].number() != 0 && built[0].serial() != stock.config);
            if !back.intact || built.len() != 1 || built[0].inventory_item() != stock.item || built[0].fitted_rows() != rows || !gamelike || !again.owns_model(m.hash) {
                return Err(format!("the {} with the police look did not read back as it was built", m.name));
            }
            println!(
                "  {} / police look on the normal spec: {} parts, {} rows under it, reads back",
                m.name,
                captured.iter().filter(|&&p| p != save::OMITTED_PART).count(),
                rows.len()
            );
        }
    }
    // A conversion with the shared police parts: the civilian parts in their order, then those
    // parts, under the police spec; and no part twice.
    let equipped = vehicles::MODELS.iter().find(|m| !doc.owns_model(m.hash) && doc.looks(m.hash).iter().any(|l| l.0 == save::Look::Equipped));
    if let (Some(m), true) = (equipped, doc.garage_room().unwrap_or(0) > 0) {
        let stock = builds::find(m.hash).ok_or("A conversion is offered for a model without a build.")?;
        let mut e = doc.stored().clone();
        e.added = vec![save::NewVehicle { model: m.hash, look: Some(save::Look::Equipped), saved: None }];
        let back = unlock(&lock(&doc.with_edits(&e)?, raw)?)?;
        let again = save::Save::parse(back.jsav)?;
        let name = format!("{} (police)", m.name);
        let copies = again.saved_builds()?;
        let built: Vec<_> = copies.iter().filter(|b| b.model == m.hash && b.name() == name).collect();
        let expected: Vec<u32> = stock.parts.iter().chain(&builds::POLICE_SHARED).copied().collect();
        let once = expected.iter().all(|p| expected.iter().filter(|q| *q == p).count() == 1);
        let sound = built.len() == 1 && built[0].inventory_item() == police_item(m)? && built[0].part_hashes().eq(expected.iter().copied());
        if !back.intact || again.warnings != doc.warnings || again.vehicles().last().map(|v| v.name.clone()) != Some(name.clone()) || !sound || !once {
            return Err(format!("the {name} with police parts did not read back as it was built ({} such vehicles)", built.len()));
        }
        println!(
            "police conversion with light bar: {name}, {} civilian parts and {} police parts, reads back as a vehicle with a record",
            stock.parts.len(),
            builds::POLICE_SHARED.len()
        );
    }
    Ok(())
}

/// No save at hand has a vest on, so the top-up is checked on a copy given a half-worn one: the
/// first character's vest (part 1 of 6) is set to 75 of 150, then the Stats option must fill it
/// and leave everything else as it was.
/// Weapons from the catalog: each character gets every catalog weapon they do not have, every
/// other one with the first mod listed for it, and each must read back with exactly the kit it
/// was built with while nothing else changes.
fn catalog_weapon_selftest(doc: &save::Save, raw: &[u8]) -> Result<(), String> {
    let mut e = doc.stored().clone();
    for c in 0..2 {
        for (n, stock) in weapons::STOCK.iter().enumerate() {
            let spec = save::joaat(stock.0);
            if doc.can_add_weapon(c, spec) {
                let first = weapons::MODS.iter().find(|m| m.0 == stock.0).filter(|_| n % 2 == 1);
                e.new_weapons.push(save::NewWeapon { character: c, spec, mods: first.map(|m| vec![(m.1, m.3)]).unwrap_or_default() });
            }
        }
    }
    if e.new_weapons.is_empty() {
        println!("catalog weapons: nothing to add in this save");
        return Ok(());
    }
    let again = save::Save::parse(unlock(&lock(&doc.with_edits(&e)?, raw)?)?.jsav)?;
    for new in &e.new_weapons {
        let stock = weapons::STOCK.iter().find(|s| save::joaat(s.0) == new.spec).ok_or("catalog weapon vanished")?;
        let mut expected: Vec<(u32, u32)> = stock.3.iter().map(|&(part, slot)| (slot, part)).collect();
        for &(slot, part) in &new.mods {
            match expected.iter_mut().find(|p| p.0 == slot) {
                Some(p) => p.1 = part,
                None => expected.push((slot, part)),
            }
        }
        let got = again
            .weapons(new.character)
            .into_iter()
            .find(|w| w.spec == new.spec && w.owned)
            .ok_or_else(|| format!("{} did not arrive for {}", stock.0, save::CHARACTERS[new.character]))?;
        let (mut a, mut b) = (got.fitted.clone(), expected);
        a.sort();
        b.sort();
        if a != b {
            return Err(format!("{} did not read back with the kit it was built with", stock.0));
        }
    }
    let mut same = again.stored().clone();
    same.new_weapons = e.new_weapons.clone();
    if same.ammo != e.ammo || same.cash != e.cash || same.levels != e.levels || same.bank != e.bank || same.plates != e.plates {
        return Err("adding catalog weapons changed something else".into());
    }
    println!(
        "catalog weapons: {} added ({} with a mod) and read back; lucia {} -> {}, jason {} -> {} weapons",
        e.new_weapons.len(),
        e.new_weapons.iter().filter(|w| !w.mods.is_empty()).count(),
        doc.weapons(0).len(),
        again.weapons(0).len(),
        doc.weapons(1).len(),
        again.weapons(1).len()
    );
    Ok(())
}

/// The wardrobe: per character, add three catalog garments of their body, wear another saved
/// outfit and put one added garment into an outfit (in place of the garment of that slot); all of
/// it must read back, and nothing else may change.
fn wardrobe_selftest(doc: &save::Save) -> Result<(), String> {
    let mut e = doc.stored().clone();
    let mut planned = Vec::new();
    for c in 0..2 {
        let (Some(clothes), Some(outfits)) = (doc.clothes(c), doc.outfits(c)) else {
            println!("wardrobe ({}): {} clothes, outfits {}", save::CHARACTERS[c], doc.clothes(c).map_or(0, <[_]>::len), doc.outfits(c).map_or(0, |o| o.list.len()));
            continue;
        };
        let body = if c == 0 { "_fr1_" } else { "_mr1_" };
        let new: Vec<u32> = garments::GARMENTS.iter().filter(|g| g.2.contains(body) && doc.can_add_garment(c, g.0)).step_by(97).take(3).map(|g| g.0).collect();
        e.new_garments.extend(new.iter().map(|&g| (c, g)));
        let other = outfits.list.iter().find(|o| o.key != outfits.active && !o.kits.is_empty()).map(|o| o.key);
        if let Some(key) = other {
            e.outfit[c] = key;
        }
        // The worn outfit gets the first new garment, in place of the one in that slot.
        let worn = outfits.list.iter().find(|o| o.key == outfits.active).ok_or("the worn outfit is not in the list")?;
        let mut kits = worn.kits.clone();
        if let Some(&g) = new.first() {
            let slot = save::catalog_garment(g).map(|x| x.1).unwrap_or(0);
            let slot_of = |item: u32| clothes.iter().find(|x| x.item == item).map(|x| x.slot);
            kits.retain(|&(item, _)| slot_of(item) != Some(slot));
            kits.push((g, save::STATE_DEFAULT));
            e.outfit_kits.push((c, worn.key, kits.clone()));
        }
        println!(
            "wardrobe ({}): {} clothes, {} outfits, wearing {:08x}; adding {}, wearing {:08x} next, worn outfit {} -> {} garments",
            save::CHARACTERS[c],
            clothes.len(),
            outfits.list.len(),
            outfits.active,
            new.len(),
            e.outfit[c],
            worn.kits.len(),
            kits.len()
        );
        planned.push((c, new, e.outfit[c], worn.key, kits));
    }
    if planned.is_empty() {
        return Ok(());
    }
    let again = save::Save::parse(doc.with_edits(&e)?)?;
    for (c, new, wearing, worn_key, kits) in &planned {
        let have = again.clothes(*c).ok_or("clothes not read back")?;
        if have.len() != doc.clothes(*c).map_or(0, <[_]>::len) + new.len() || new.iter().any(|g| !have.iter().any(|x| x.item == *g && !x.worn)) {
            return Err(format!("added garments did not read back for {}", save::CHARACTERS[*c]));
        }
        let o = again.outfits(*c).ok_or("outfits not read back")?;
        if o.active != *wearing || again.stored().outfit[*c] != *wearing {
            return Err(format!("the worn outfit did not read back for {}", save::CHARACTERS[*c]));
        }
        if o.list.iter().find(|x| x.key == *worn_key).map(|x| &x.kits) != Some(kits) {
            return Err(format!("the outfit's garments did not read back for {}", save::CHARACTERS[*c]));
        }
    }
    // Nothing else changed.
    let (mut a, mut b) = (again.stored().clone(), doc.stored().clone());
    (a.outfit, b.outfit) = ([0, 0], [0, 0]);
    if a != b || !again.warnings.is_empty() && again.warnings != doc.warnings {
        return Err("the wardrobe edit changed something else".into());
    }
    // A garment the character already has is refused.
    if let Some(g) = doc.clothes(0).and_then(|cl| cl.iter().find(|g| save::catalog_garment(g.item).is_some())) {
        let mut twice = doc.stored().clone();
        twice.new_garments.push((0, g.item));
        if doc.with_edits(&twice).is_ok() {
            return Err("a garment the character already has was added again".into());
        }
    }
    println!("wardrobe: {} garments added, outfits switched and changed, read back", planned.iter().map(|p| p.1.len()).sum::<usize>());
    // A whole cloned outfit (the first, Naked) into each character's first empty outfit, worn.
    let mut whole = doc.stored().clone();
    let mut put = Vec::new();
    for c in 0..2 {
        let (Some(o), Some(preset)) = (doc.outfits(c), outfit_presets::OUTFIT_PRESETS.iter().find(|p| p.character == c)) else { continue };
        let Some(slot) = o.list.iter().find(|x| x.kits.is_empty()) else { continue };
        whole.outfit_kits.push((c, slot.key, preset.kits.to_vec()));
        whole.outfit[c] = slot.key;
        put.push((c, slot.key, preset));
    }
    if !put.is_empty() {
        let again = save::Save::parse(doc.with_edits(&whole)?)?;
        for (c, key, preset) in &put {
            let o = again.outfits(*c).ok_or("outfits not read back")?;
            if o.active != *key || o.list.iter().find(|x| x.key == *key).map(|x| x.kits.as_slice()) != Some(preset.kits) {
                return Err(format!("the whole outfit did not read back for {}", save::CHARACTERS[*c]));
            }
            println!("whole outfit ({}): \"{}\" ({} pieces) into outfit {:08x}, worn, read back", save::CHARACTERS[*c], preset.name, preset.kits.len(), key);
        }
    }
    Ok(())
}

/// Named weapon finishes: for one character, add a finish to one weapon (not in use) and add one to
/// another weapon and put it in use; both must read back, each weapon with exactly one kit in use.
fn finish_selftest(doc: &save::Save) -> Result<(), String> {
    for c in 0..2 {
        let candidates: Vec<(u32, u32)> = doc
            .weapons(c)
            .iter()
            .filter(|w| w.owned && !w.kits.is_empty())
            .filter_map(|w| {
                let id = weapons::WEAPONS.iter().find(|x| save::joaat(x.0) == w.spec)?.0;
                let kit = weapons::finishes(id).into_iter().find(|k| !w.kits.iter().any(|(item, _)| *item == k.0))?;
                Some((w.spec, kit.0))
            })
            .take(2)
            .collect();
        if candidates.len() < 2 {
            continue;
        }
        let mut e = doc.stored().clone();
        e.finishes.push(save::NewFinish { character: c, spec: candidates[0].0, kit: candidates[0].1, wear: false });
        e.finishes.push(save::NewFinish { character: c, spec: candidates[1].0, kit: candidates[1].1, wear: true });
        let again = save::Save::parse(doc.with_edits(&e)?)?;
        let kits = |d: &save::Save, spec: u32| d.weapons(c).into_iter().find(|w| w.spec == spec).map(|w| w.kits).unwrap_or_default();
        let (a, b) = (kits(&again, candidates[0].0), kits(&again, candidates[1].0));
        let in_use = |k: &[(u32, bool)]| k.iter().filter(|x| x.1).count();
        if !a.iter().any(|x| x.0 == candidates[0].1 && !x.1) || !b.iter().any(|x| x.0 == candidates[1].1 && x.1) || in_use(&a) != 1 || in_use(&b) != 1 {
            return Err(format!("finishes did not read back for {}: {a:?} {b:?}", save::CHARACTERS[c]));
        }
        if a.len() != kits(doc, candidates[0].0).len() + 1 || b.len() != kits(doc, candidates[1].0).len() + 1 {
            return Err("a finish was not added as one kit".into());
        }
        if again.stored().levels != doc.stored().levels || again.stored().cash != doc.stored().cash || again.weapons(c).len() != doc.weapons(c).len() {
            return Err("adding a finish changed something else".into());
        }
        // Switching back to a kit the weapon has: no new row, the old kit in use again.
        let old = kits(doc, candidates[1].0).into_iter().find(|k| k.1).map(|k| k.0);
        if let Some(old) = old {
            let mut back = again.stored().clone();
            back.finishes.clear();
            let names = weapons::finishes(weapons::WEAPONS.iter().find(|w| save::joaat(w.0) == candidates[1].0).map_or("", |w| w.0));
            if names.iter().any(|k| k.0 == old) {
                back.finishes.push(save::NewFinish { character: c, spec: candidates[1].0, kit: old, wear: true });
                let third = save::Save::parse(again.with_edits(&back)?)?;
                let k = kits(&third, candidates[1].0);
                if k.len() != b.len() || !k.iter().any(|x| x.0 == old && x.1) || in_use(&k) != 1 {
                    return Err("switching to a finish the weapon has did not read back".into());
                }
            }
        }
        let name =
            |spec: u32, kit: u32| format!("{} -> {}", weapons::WEAPONS.iter().find(|w| save::joaat(w.0) == spec).map_or("?", |w| w.1), weapons::kit_name(kit).unwrap_or("?"));
        println!("finishes ({}): {} added; {} added and in use; read back", save::CHARACTERS[c], name(candidates[0].0, candidates[0].1), name(candidates[1].0, candidates[1].1));
        return Ok(());
    }
    println!("finishes: no weapon here with a finish it lacks");
    Ok(())
}

fn armour_selftest(jsav: &[u8]) -> Result<(), String> {
    const EMPTY: &[u8] = b"\"$0x45b925e3\":0.000000,\"$0x9f8e2fa0\":0.000000";
    const WORN: &[u8] = b"\"$0x45b925e3\":75.000000,\"$0x9f8e2fa0\":150.000000";
    let find = |hay: &[u8], needle: &[u8], from: usize| hay[from..].windows(needle.len()).position(|w| w == needle).map(|p| p + from);
    let before = save::Save::parse(jsav.to_vec())?;
    if !(0..2).any(|c| before.armour(c) == Some((0.0, 0.0))) {
        println!("armour: no character has a bare vest in this save to test the top-up on");
        return Ok(());
    }
    let mut placed = false;
    let worn = save::reindex(jsav, |body| {
        let Some(parts) = find(body, b"\"$0x5e8a4ee1\":", 0) else { return };
        let Some(first) = find(body, EMPTY, parts) else { return };
        let Some(vest) = find(body, EMPTY, first + EMPTY.len()) else { return };
        body.splice(vest..vest + EMPTY.len(), WORN.iter().copied());
        placed = true;
    })?;
    if !placed {
        println!("armour: no bare vest in this save to test the top-up on");
        return Ok(());
    }
    let doc = save::Save::parse(worn)?;
    // The test vest is put in the second bare armour part after the parts list: in most saves a
    // character's vest, in some another bare part. Then there is nothing to test the top-up on.
    let Some(c) = (0..2).find(|&c| doc.armour(c) == Some((75.0, 150.0))) else {
        println!("armour: the test vest landed on a part that is not a character's vest: {:?} {:?}", doc.armour(0), doc.armour(1));
        return Ok(());
    };
    let mut fill = doc.stored().clone();
    fill.max_stats = true;
    let full = save::Save::parse(doc.with_edits(&fill)?)?;
    let untouched = save::Save::parse(doc.with_edits(doc.stored())?)?;
    println!("armour top-up ({}): {:?} -> {:?}", save::CHARACTERS[c], doc.armour(c), full.armour(c));
    // The other character's vest is topped up too when it is worn, and left alone when bare or full.
    let other = doc.armour(1 - c).map(|(have, max)| if have < max { (max, max) } else { (have, max) });
    if full.armour(c) != Some((150.0, 150.0)) || full.armour(1 - c) != other || untouched.armour(c) != Some((75.0, 150.0)) {
        return Err("a worn vest was not topped up".into());
    }
    Ok(())
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut open = None;
    let mut shot = None;
    let mut screen = None;
    match args.first().map(String::as_str) {
        Some("--selftest") if args.len() == 2 || args.len() == 3 => {
            if let Err(e) = selftest(&args[1], args.get(2)) {
                println!("SELFTEST FAILED: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        // --donortest <SARC> [out SARC]: copy each vehicle out of the save and back in; with a
        // second path, also write the save without the first such vehicle there.
        Some("--donortest") if args.len() == 2 || args.len() == 3 => {
            let run = || -> Result<(), String> {
                let raw = std::fs::read(&args[1]).map_err(|e| e.to_string())?;
                donor_selftest(&save::Save::parse(unlock(&raw)?.jsav)?, &raw, args.get(2))
            };
            if let Err(e) = run() {
                println!("DONORTEST FAILED: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        // --removetest <decrypted.jsav> <out folder>: write the save without each vehicle in turn,
        // without every other one, and without all but the first, for checking outside the tool.
        Some("--removetest") if args.len() == 3 => {
            let run = || -> Result<(), String> {
                let doc = save::Save::parse(std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
                let all: Vec<i64> = (0..doc.vehicles().len()).filter_map(|i| doc.vehicle_guid(i)).chain((0..doc.pending().len()).filter_map(|n| doc.pending_guid(n))).collect();
                let put = |name: String, gone: Vec<i64>| -> Result<(), String> {
                    let mut e = doc.stored().clone();
                    e.removed = gone;
                    let out = doc.with_edits(&e)?;
                    save::Save::parse(out.clone())?;
                    std::fs::write(std::path::Path::new(&args[2]).join(name), out).map_err(|e| e.to_string())
                };
                std::fs::write(std::path::Path::new(&args[2]).join("original.jsav"), doc.with_edits(doc.stored())?).map_err(|e| e.to_string())?;
                for (n, g) in all.iter().enumerate() {
                    put(format!("one-{n}.jsav"), vec![*g])?;
                }
                put("odd.jsav".into(), all.iter().copied().step_by(2).collect())?;
                put("most.jsav".into(), all.iter().copied().skip(1).collect())?;
                put("all.jsav".into(), all.clone())?;
                println!("{} vehicles, {} rows without one: wrote {} saves", doc.vehicles().len(), doc.pending().len(), all.len() + 3);
                Ok(())
            };
            if let Err(e) = run() {
                println!("REMOVETEST FAILED: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        // --updatetest <release.zip>: the parts of the updater that need no network. Prints the
        // SHA-256 of the NeonTide.exe inside the zip.
        Some("--updatetest") if args.len() == 2 => {
            let run = || -> Result<(), String> {
                if update::sha256_hex(b"abc") != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" || update::sha256_hex(&[b'a'; 119]).len() != 64 {
                    return Err("SHA-256 is wrong".into());
                }
                let order = [
                    ("0.5.0", "0.4.1", true),
                    ("0.4.1", "0.4.1", false),
                    ("0.4.1", "0.5.0", false),
                    ("0.10.0", "0.9.9", true),
                    ("1.0.0", "0.99.99", true),
                    ("0.5", "0.4.1", false),
                    ("x", "0.4.1", false),
                ];
                if let Some(bad) = order.iter().find(|(a, b, want)| update::newer(a, b) != *want) {
                    return Err(format!("version order is wrong for {bad:?}"));
                }
                let good = "version=0.5.0\r\nzip=NeonTide-0.5.0.zip\r\nsha256=846A615F5B53918B0E9153B3DADDE4AB88D3A11495A5A4B512F800553D77C97C\r\n";
                let read = update::parse_manifest(good)?;
                if read.version != "0.5.0" || read.zip != "NeonTide-0.5.0.zip" || read.sha256 != "846a615f5b53918b0e9153b3dadde4ab88d3a11495a5a4b512f800553d77c97c" {
                    return Err(format!("manifest read wrong: {read:?}"));
                }
                for bad in [
                    "",
                    "version=0.5.0",
                    &good.replace("NeonTide-0.5.0.zip", "../x.zip"),
                    &good.replace("NeonTide-0.5.0.zip", "https://example.com/x.zip"),
                    &good.replace("846A", "846"),
                    &good.replace("0.5.0\r", "new\r"),
                ] {
                    if update::parse_manifest(bad).is_ok() {
                        return Err(format!("a bad manifest was accepted: {bad:?}"));
                    }
                }
                let zip = std::fs::read(&args[1]).map_err(|e| e.to_string())?;
                let exe = update::unzip_exe(&zip)?;
                if update::unzip_exe(&zip[..zip.len() / 2]).is_ok() || update::unzip_exe(b"not a zip").is_ok() {
                    return Err("a broken zip was accepted".into());
                }
                println!("exe in zip: {} bytes sha256={}", exe.len(), update::sha256_hex(&exe));
                Ok(())
            };
            if let Err(e) = run() {
                println!("UPDATETEST FAILED: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        // --updatecheck [latest.txt] [out.exe]: ask the site what the latest release is (or read
        // that from a local file) and, with an output name, download and verify it to that file.
        // Nothing is installed.
        Some("--updatecheck") if args.len() <= 3 => {
            let run = || -> Result<(), String> {
                let release = match args.get(1).filter(|a| a.as_str() != "-") {
                    Some(file) => update::parse_manifest(&std::fs::read_to_string(file).map_err(|e| e.to_string())?)?,
                    None => update::latest()?,
                };
                println!("running {} site has {} ({}) newer={}", update::VERSION, release.version, release.zip, update::newer(&release.version, update::VERSION));
                if let Some(out) = args.get(2) {
                    let (done, total) = (std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0));
                    let exe = update::download(&release, &done, &total)?;
                    println!("downloaded and verified: {} bytes sha256={}", exe.len(), update::sha256_hex(&exe));
                    std::fs::write(out, exe).map_err(|e| e.to_string())?;
                }
                Ok(())
            };
            if let Err(e) = run() {
                println!("UPDATECHECK FAILED: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        // --share <SARC> [--check]: send one save to the community file (or only say whether it
        // could be sent), the same way the Share button does.
        Some("--share") if args.len() == 2 || (args.len() == 3 && args[2] == "--check") => {
            let raw = match std::fs::read(&args[1]) {
                Ok(raw) => raw,
                Err(e) => {
                    println!("SHARE FAILED: could not read {}: {e}", args[1]);
                    std::process::exit(1);
                }
            };
            let folder = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("NeonTide files")));
            match share::refusal(&raw, folder) {
                Some(why) => {
                    println!("SHARE REFUSED: {why}");
                    std::process::exit(1);
                }
                None if args.len() == 3 => println!("can be shared: a sealed save the game wrote"),
                None => match share::send(&raw) {
                    Ok(m) => println!("shared: {m}"),
                    Err(e) => {
                        println!("SHARE FAILED: {e}");
                        std::process::exit(1);
                    }
                },
            }
            return Ok(());
        }
        // --shot <out.png> [SARC] [menu|lucia|jason|bank]: render one screen to a PNG and exit.
        Some("--shot") if args.len() >= 2 => {
            shot = Some(PathBuf::from(&args[1]));
            // "-" in place of the save: render the start screen.
            open = args.get(2).filter(|a| a.as_str() != "-").map(PathBuf::from);
            screen = args.get(3).cloned();
        }
        Some(p) if !p.starts_with("--") => open = Some(PathBuf::from(p)),
        _ => {}
    }

    // An update leaves the exe that was running beside the new one: clear it away now.
    if shot.is_none() {
        update::cleanup();
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Neon Tide")
            .with_decorations(false)
            .with_icon(std::sync::Arc::new(eframe::egui::IconData { rgba: include_bytes!("../assets/icon_256.rgba").to_vec(), width: 256, height: 256 }))
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([1040.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native("Neon Tide", options, Box::new(move |cc| Ok(Box::new(ui::App::new(cc, open, shot, screen)))))
}
