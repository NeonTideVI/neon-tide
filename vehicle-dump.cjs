// Read-only look at the vehicles in a decrypted GTA VI save (.jsav). Nothing is written to the save.
//
//   node vehicle-dump.cjs <save.jsav>                 one line per vehicle
//   node vehicle-dump.cjs <save.jsav> 12345678 ...    also the details of the vehicles with these plates
//   node vehicle-dump.cjs <save.jsav> --all           details of every vehicle
//   node vehicle-dump.cjs <save.jsav> --json out.json also write every record's parts and sections
//
// A decrypted copy of a save is in "NeonTide files\decrypted" once the save has been opened in
// Neon Tide. Model names and the tool's own builds are read from neon-save-editor\src as text.
const fs = require('fs');
const path = require('path');
const { crc32 } = require('node:zlib');

const args = process.argv.slice(2);
const jsavPath = args.shift();
if (!jsavPath) { console.log('usage: node vehicle-dump.cjs <save.jsav> [plate ...] [--all] [--json out.json]'); process.exit(1); }
const all = args.includes('--all');
const jsonAt = args.indexOf('--json');
const outPath = jsonAt >= 0 ? args[jsonAt + 1] : null;
const want = args.filter((a, i) => !a.startsWith('--') && i !== jsonAt + 1 || (jsonAt < 0 && !a.startsWith('--'))).map((a) => a.toUpperCase());
const src = path.join(__dirname, 'neon-save-editor', 'src');

function joaat(s) {
  let h = 0;
  for (const ch of Buffer.from(s.toLowerCase(), 'latin1')) {
    h = (h + ch) >>> 0; h = (h + (h << 10)) >>> 0; h = (h ^ (h >>> 6)) >>> 0;
  }
  h = (h + (h << 3)) >>> 0; h = (h ^ (h >>> 11)) >>> 0; h = (h + (h << 15)) >>> 0;
  return h >>> 0;
}
const hex = (v) => '0x' + (v >>> 0).toString(16).padStart(8, '0');

// The save's JSON body: it starts after a binary header and ends before a binary tail.
const raw = fs.readFileSync(jsavPath);
const start = raw.indexOf('{"CodeSaveBlocks":[');
if (start < 0) { console.log('This is not a decrypted save: no CodeSaveBlocks in it.'); process.exit(1); }
let depth = 0, inStr = false, end = -1;
for (let i = start; i < raw.length; i++) {
  const c = raw[i];
  if (inStr) { if (c === 0x5c) i++; else if (c === 0x22) inStr = false; continue; }
  if (c === 0x22) inStr = true;
  else if (c === 0x7b || c === 0x5b) depth++;
  else if (c === 0x7d || c === 0x5d) { depth--; if (depth === 0) { end = i + 1; break; } }
}
// Adjacent inventory GUIDs exceed Number's precision. Keep their decimal tokens for joins.
const doc = JSON.parse(raw.slice(start, end).toString('latin1'), (_, value, context) => {
  if (typeof value === 'number' && Number.isInteger(value) && !Number.isSafeInteger(value)) {
    if (!context?.source) throw new Error('Reading 64-bit inventory IDs requires Node.js 22 or newer.');
    return context.source;
  }
  return value;
});

function findKey(node, key, hits = []) {
  if (Array.isArray(node)) { for (const v of node) findKey(v, key, hits); }
  else if (node && typeof node === 'object') {
    for (const k of Object.keys(node)) { if (k === key) hits.push(node[k]); findKey(node[k], key, hits); }
  }
  return hits;
}
const data = (v) => (v && typeof v === 'object' && !Array.isArray(v) && '$data' in v ? v.$data : (v && v.$content ? [] : v));
const u = (v) => (typeof v === 'number' ? v >>> 0 : (typeof v === 'string' && /^0x/i.test(v) ? parseInt(v, 16) >>> 0 : v));

// Models, builds and police builds from the tool's sources.
const models = {};
const builds = {};
const paints = {};
try {
  for (const m of fs.readFileSync(path.join(src, 'vehicles.rs'), 'latin1').matchAll(/Model \{ hash: (0x[0-9a-f]+), id: "([^"]+)", name: "([^"]+)", class: "([^"]+)"/g)) models[parseInt(m[1], 16)] = { id: m[2], name: m[3], cls: m[4] };
  const text = fs.readFileSync(path.join(src, 'builds.rs'), 'latin1');
  for (const m of text.matchAll(/Build \{ model: (0x[0-9a-f]+), spec: (0x[0-9a-f]+), config: (0x[0-9a-f]+), item: (0x[0-9a-f]+), air: (\w+), sure: (\w+), preset: (0x[0-9a-f]+|0), donor: (\w+), parts: &\[([^\]]*)\]/g)) {
    builds[parseInt(m[1], 16)] = { what: 'stock build', spec: parseInt(m[2], 16), config: parseInt(m[3], 16), item: parseInt(m[4], 16), sure: m[6] === 'true', donor: m[8] === 'true', parts: m[9].split(',').map((s) => s.trim()).filter(Boolean).map((s) => parseInt(s, 16)) };
  }
  // The game's own police builds: (model, parts) entries of `pub const POLICE`.
  const policeAt = text.indexOf('pub const POLICE:');
  if (policeAt >= 0) {
    for (const m of text.slice(policeAt, text.indexOf('\n];', policeAt)).matchAll(/\((0x[0-9a-f]+), &\[([^\]]*)\]\)/g)) {
      builds['police:' + parseInt(m[1], 16)] = { what: 'police build', parts: m[2].split(',').map((s) => s.trim()).filter(Boolean).map((s) => parseInt(s, 16)) };
    }
  }
  for (const m of text.matchAll(/Markings \{ paint: (0x[0-9a-f_]+), name: "([^"]+)"/g)) { const h = parseInt(m[1].replace(/_/g, ''), 16) >>> 0; if (!paints[h]) paints[h] = m[2]; }
} catch (e) {
  console.log('(the tool\'s sources were not found next to this script: models are shown as hashes)');
}
const specNames = {};
for (const h of Object.keys(models)) {
  const id = models[h].id;
  for (const kind of ['base', 'police', 'taxi', 'lifeguard']) {
    specNames[joaat(`${id}_${kind}_spec`)] = `${id}_${kind}_spec`;
    specNames[joaat(`vehiclespec_${id}_${kind}_spec_item`)] = `vehiclespec_${id}_${kind}_spec_item`;
  }
}
// The few part names that are public, and the names of things that break off.
const partNames = {};
for (const n of ['cmn_siren_roofbar1_02', 'caliper_2pot_001', 'caliper_4pot_001', 'brakedisc_std_001', 'rim_serv911_03', 'rim_serv911_04', 'tyre_car_001', 'tyre_truck_001', 'buffalo6_bullbar_light_03', 'montagne_bullbar_heavy_02', 'montagne_pol_cargo_partition_02']) partNames[joaat(n)] = n;
const boneNames = {};
for (const n of ['windscreen', 'windscreen_r', 'window_lf', 'window_rf', 'window_lr', 'window_rr', 'bumper_f', 'bumper_r', 'headlight_l', 'headlight_r', 'taillight_l', 'taillight_r', 'door_dside_f', 'door_pside_f', 'door_dside_r', 'door_pside_r', 'bonnet', 'boot', 'wheel_lf', 'wheel_rf', 'wheel_lr', 'wheel_rr', 'mirror_l', 'mirror_r', 'wing_lf', 'wing_rf']) boneNames[joaat(n)] = n;

// Vehicle records.
const list = findKey(doc, '$0x74b31be3')[0] || [];
const records = [];
for (const rec of list) {
  const bytes = Buffer.from(data(rec['$0x08ccb621']));
  if (bytes.length < 38) continue;
  const crcOk = crc32(bytes) === u(rec['$0x5405a4f4']);
  const r = { key: u(rec['$0x1b60404d']), len: bytes.length, crcOk, spec: bytes.readUInt32LE(16), model: bytes.readUInt32LE(20), h24: bytes.readUInt16LE(24), sections: [], parts: [], plate: '', footer: null };
  let at = 26;
  while (at + 12 <= bytes.length) {
    const id = bytes.readUInt32LE(at), len = bytes.readUInt32LE(at + 4), flag = bytes.readUInt32LE(at + 8);
    if (id === 0xffffffff) { r.footer = len; break; }
    const body = bytes.slice(at + 12, at + 12 + len);
    r.sections.push({ id, len, flag, body });
    if (id === 1) { const n = body.readUInt32LE(0); for (let i = 0; i < n; i++) r.parts.push(body.readUInt32LE(4 + 4 * i)); }
    if (id === 7) r.plate = body.toString('latin1').replace(/\0+$/, '');
    at += 12 + len;
  }
  records.push(r);
}

// The inventory's vehicle tables (who owns what) and main tables (what is fitted).
const rows = {};
const columnNames = { '$0xb4bfeab1': 'guid', '$0xc5730137': 'parentIdx', '$0xbe8e255c': 'item', '$0x12ae4287': 'slot', '$0xe3fead7a': 'qty', '$0x63b44f39': 'outOfGarage', '$0x3ac987de': 'modShops', '$0xc63eb2eb': 'parkingSpots', '$0x851442d9': 'config', '$0xb3d46c50': 'nick1', '$0xa5a2cfed': 'nick2', '$0xd65b1f97': 'saveKey', '$0x28ce0fff': 'bitSets', '$0xfb1eff6a': 'owner', '$0xb4ca9f4d': 'property', '$0xa0481ea1': 'repairCost', '$0xcba9e511': 'originalPreset', '$0x953769aa': 'flag953769aa', '$0x6a775761': 'radio' };
const column = (tbl, key) => { const v = data(tbl[key]); return Array.isArray(v) ? v : []; };
for (const inv of findKey(doc, '$0x789bdd41')[0] || []) {
  const veh = inv['$0x6ebbccb1'];
  if (!veh) continue;
  const keys = column(veh, '$0xd65b1f97');
  keys.forEach((k, i) => {
    const row = { _inv: inv };
    for (const c of Object.keys(veh)) { const v = column(veh, c); if (v.length === keys.length) row[c] = v[i]; }
    if (u(k) !== 0) rows[u(k)] = row;
  });
}

const tracked = new Map();
const tracking = findKey(doc.ScriptSaveBlocks, '$0x39f9d084')[0];
for (const entry of findKey(tracking, '$0x464def97')[0] || []) {
  const key = u(entry['$0x044dcf59']), serial = u(entry['$0xfc9de891']);
  if (key && serial) tracked.set(key, serial);
}
const out = {};
console.log(`${records.length} vehicle records\n`);
for (const r of records) {
  const m = models[r.model];
  const row = rows[r.key];
  const paint = r.parts.filter((p) => paints[p]).map((p) => paints[p]);
  const state = !row ? 'no ownership row' : r.sections.some((s) => s.id === 9) ? 'world record' : 'parked record';
  console.log(`${(r.plate || '').padEnd(8)}  ${(m ? m.name : hex(r.model)).padEnd(30)} ${(specNames[r.spec] || hex(r.spec)).padEnd(26)} ${String(r.parts.length).padStart(3)} parts  ${state.padEnd(20)} CRC ${r.crcOk ? 'OK' : 'MISMATCH'}${paint.length ? '  markings: ' + paint.join(', ') : ''}`);
  const label = r.plate && !Object.hasOwn(out, r.plate) ? r.plate : hex(r.key);
  out[label] = { key: r.key, plate: r.plate, model: r.model, spec: r.spec, crcOk: r.crcOk, owned: !!row,
    inventorySerial: row ? u(row['$0x851442d9']) : null, trackedSerial: tracked.get(r.key) ?? null,
    parts: r.parts, sections: r.sections.map((s) => ({ id: s.id, len: s.len, flag: s.flag, hex: s.body.toString('hex') })) };
}

for (const r of records) {
  if (!all && !want.includes((r.plate || '').toUpperCase().trim())) continue;
  const m = models[r.model];
  console.log(`\n===== ${r.plate}  ${m ? m.name : hex(r.model)}  (${specNames[r.spec] || hex(r.spec)})`);
  console.log(`  record: ${r.len} bytes, key ${hex(r.key)}, model ${hex(r.model)}, bytes 24-25 = ${r.h24}, value after the end mark = ${r.footer}`);
  const row = rows[r.key];
  if (tracked.has(r.key)) console.log('  ScriptVehicleTracking serial linked by save key: ' + hex(tracked.get(r.key)));
  if (row) {
    const cells = [];
    for (const c of Object.keys(row)) { if (c === '_inv') continue; let v = row[c]; if (c !== '$0xb4bfeab1' && typeof v === 'number' && Math.abs(v) > 100000) v = hex(v) + (specNames[v >>> 0] ? ` (${specNames[v >>> 0]})` : ''); cells.push(`${columnNames[c] || c}=${JSON.stringify(v)}`); }
    console.log('  row: ' + cells.join('  '));
    const main = row._inv['$0xfc8f2620'];
    if (main) {
      const guids = column(main, '$0xb4bfeab1'), pidx = column(main, '$0xc5730137'), items = column(main, '$0xbe8e255c'), slots = column(main, '$0x12ae4287');
      const parents = column(row._inv, '$0xd558e4da').length ? column(row._inv, '$0xd558e4da') : column(main, '$0xd558e4da');
      const kids = [];
      guids.forEach((g, i) => { if (parents[pidx[i]] === row['$0xb4bfeab1']) kids.push(`${hex(u(items[i]))}@${hex(u(slots[i]))}`); });
      console.log(`  fitted (item@slot), directly under the row: ${kids.length}${kids.length ? ': ' + kids.join(' ') : ''}`);
    }
  } else console.log('  no row in a vehicle table: the save holds this vehicle but it is not on the vehicle list');
  // A police car is held against the tool's police build of the model when it has one.
  const isPolice = (specNames[r.spec] || '').endsWith('_police_spec') && m && !m.id.endsWith('_police');
  const stock = builds[r.model];
  if (isPolice && row && stock && r.spec !== stock.spec && u(row['$0x851442d9']) === stock.config) {
    console.log('  police inventory row carries the civilian catalog serial ' + hex(stock.config));
  }
  const b = (isPolice && builds['police:' + r.model]) || builds[r.model];
  if (b) {
    const A = new Set(r.parts), B = new Set(b.parts);
    const same = r.parts.length === b.parts.length && r.parts.every((p, i) => p === b.parts[i]);
    console.log(`  against the tool's ${b.what === 'police build' ? 'police' : b.donor ? 'shared-car' : 'stock'} build (${b.parts.length} parts): ${same ? 'identical' : `only in the save ${r.parts.filter((p) => !B.has(p)).length}, only in the tool ${b.parts.filter((p) => !A.has(p)).length}`}`);
    if (!same) {
      console.log('    only in the save: ' + r.parts.filter((p) => !B.has(p)).map(hex).join(' '));
      console.log('    only in the tool: ' + b.parts.filter((p) => !A.has(p)).map(hex).join(' '));
    }
  } else console.log('  the tool has no build for this model');
  console.log('  parts: ' + r.parts.map((p) => hex(p) + (partNames[p] ? `=${partNames[p]}` : paints[p] ? `=PAINT JOB (${paints[p]})` : '')).join(' '));
  for (const s of r.sections) {
    if (s.id === 1) continue;
    let note = '';
    if (s.id === 3 && s.len >= 4) { const n = s.body.readUInt32LE(0); const hs = []; for (let i = 0; i < n && 8 + 4 * i <= s.len; i++) hs.push(s.body.readUInt32LE(4 + 4 * i)); note = `  broken off: ${hs.map((h) => boneNames[h] || hex(h)).join(', ') || 'nothing'}`; }
    if (s.id === 4 && s.len >= 4) note = `  marks on the body: ${s.body.readUInt32LE(0)}`;
    if (s.id === 5 && s.len >= 4) note = `  first number: ${s.body.readFloatLE(0).toFixed(3)}`;
    if (s.id === 7) note = `  plate "${s.body.toString('latin1')}"`;
    if (s.id === 8 && s.len >= 4) note = `  ${s.body.readUInt32LE(0)} named values`;
    console.log(`  section ${s.id} (flag ${s.flag}, ${s.len} bytes)${note}${s.len <= 64 && s.id !== 7 ? '  ' + s.body.toString('hex') : ''}`);
  }
}
if (outPath) { fs.writeFileSync(outPath, JSON.stringify(out)); console.log(`\nwrote ${outPath}`); }
