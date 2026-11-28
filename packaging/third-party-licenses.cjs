// Writes THIRD-PARTY-LICENSES.txt for a release: the credits, then every Rust library that goes
// into the Windows program, with its licence and the licence files it ships with.
//
//   node packaging/third-party-licenses.cjs <out file>
//
// Run from the repository root. Needs cargo (it reads `cargo metadata`) and Node.js 18 or newer.
'use strict';
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const out = process.argv[2];
if (!out) {
  console.error('usage: node packaging/third-party-licenses.cjs <out file>');
  process.exit(1);
}
const root = path.resolve(__dirname, '..');
const meta = JSON.parse(
  execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc'], {
    cwd: path.join(root, 'neon-save-editor'),
    maxBuffer: 256 << 20,
    encoding: 'utf8',
  }),
);

// Only what the program links: the dependency graph from the program itself, without
// build-time-only and dev-only libraries.
const byId = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const keep = new Set();
const todo = [...meta.workspace_members];
while (todo.length) {
  const id = todo.pop();
  const node = nodes.get(id);
  if (!node) continue;
  for (const dep of node.deps) {
    const normal = dep.dep_kinds.some((k) => k.kind === null);
    if (normal && !keep.has(dep.pkg)) {
      keep.add(dep.pkg);
      todo.push(dep.pkg);
    }
  }
}
const members = new Set(meta.workspace_members);
const crates = [...keep]
  .filter((id) => !members.has(id))
  .map((id) => byId.get(id))
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version, undefined, { numeric: true }));

const rule = '='.repeat(78);
let text = fs.readFileSync(path.join(root, 'CREDITS.md'), 'utf8').replace(/\r\n/g, '\n').trimEnd() + '\n\n\n';
text += 'THIRD-PARTY SOFTWARE IN NEON TIDE\n=================================\n\n';
text += 'Neon Tide is built with the open-source Rust libraries listed below. Each is used\n';
text += 'under the licence shown; the licence texts shipped with each library follow the list.\n\n';
for (const c of crates) {
  text += `${c.name.padEnd(28)} ${c.version.padEnd(10)} ${c.license || (c.license_file ? 'see its licence file' : 'not stated')}\n`;
}
text += '\n';
const licenceFile = /^(licen[cs]e|copying|notice|unlicense|copyright)/i;
for (const c of crates) {
  const dir = path.dirname(c.manifest_path);
  const files = fs
    .readdirSync(dir)
    .filter((f) => licenceFile.test(f) && fs.statSync(path.join(dir, f)).isFile())
    .sort();
  if (c.license_file && !files.includes(path.basename(c.license_file))) files.push(c.license_file);
  for (const f of files) {
    const body = fs.readFileSync(path.resolve(dir, f), 'utf8').replace(/\r\n/g, '\n').trimEnd();
    text += `\n${rule}\n${c.name} ${c.version} - ${path.basename(f)}\n${rule}\n\n${body}\n`;
  }
  if (!files.length) text += `\n${rule}\n${c.name} ${c.version} - no licence file shipped; licence: ${c.license}\n${rule}\n`;
}
fs.writeFileSync(out, text);
console.log(`${crates.length} libraries written to ${out}`);
