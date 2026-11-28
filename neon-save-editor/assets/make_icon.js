// Draws the app icon (a striped sunset on a dark rounded tile) and writes
// icon.ico (several sizes) and icon_256.rgba (raw pixels for the window icon).
//   node make_icon.js
const fs = require('fs');
const path = require('path');

const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * Math.min(1, Math.max(0, t)));

// colour + coverage at a point, u and v in 0..1
function sample(u, v) {
  // rounded tile
  const r = 0.225, dx = Math.max(Math.abs(u - 0.5) - (0.5 - r), 0), dy = Math.max(Math.abs(v - 0.5) - (0.5 - r), 0);
  if (Math.hypot(dx, dy) > r) return [0, 0, 0, 0];
  let c = mix([18, 9, 36], [74, 22, 96], v);
  // glow around the sun
  const sx = 0.5, sy = 0.53, sr = 0.285;
  const d = Math.hypot(u - sx, v - sy);
  c = mix(c, [255, 80, 160], 0.55 * Math.max(0, 1 - (d - sr) / (sr * 0.9)) ** 2 * (d > sr ? 1 : 0));
  if (d <= sr) {
    const k = (v - (sy - sr)) / (2 * sr);              // 0 at the top of the sun, 1 at the bottom
    const below = (v - sy) / sr;                        // > 0 in the lower half
    let gap = false;
    if (below > 0.08) { const band = (below - 0.08) / 0.92; const phase = (band * 3.2) % 1; gap = phase < 0.20 + 0.30 * band; }
    if (!gap) c = mix([255, 226, 120], [255, 70, 150], k);
  }
  return [...c, 255];
}

function render(size) {
  const px = Buffer.alloc(size * size * 4), n = size >= 128 ? 3 : 5;
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
    let acc = [0, 0, 0, 0];
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
      const s = sample((x + (i + 0.5) / n) / size, (y + (j + 0.5) / n) / size);
      const a = s[3] / 255; acc[0] += s[0] * a; acc[1] += s[1] * a; acc[2] += s[2] * a; acc[3] += a;
    }
    const a = acc[3] / (n * n), o = (y * size + x) * 4;
    px[o] = acc[3] ? Math.round(acc[0] / acc[3]) : 0; px[o + 1] = acc[3] ? Math.round(acc[1] / acc[3]) : 0; px[o + 2] = acc[3] ? Math.round(acc[2] / acc[3]) : 0; px[o + 3] = Math.round(a * 255);
  }
  return px;
}

// One ICO entry as an uncompressed 32-bit bitmap (bottom-up BGRA plus an empty mask).
function dib(size, rgba) {
  const maskRow = Math.ceil(size / 32) * 4;
  const out = Buffer.alloc(40 + size * size * 4 + maskRow * size);
  out.writeUInt32LE(40, 0); out.writeInt32LE(size, 4); out.writeInt32LE(size * 2, 8); out.writeUInt16LE(1, 12); out.writeUInt16LE(32, 14);
  out.writeUInt32LE(size * size * 4 + maskRow * size, 20);
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
    const s = ((size - 1 - y) * size + x) * 4, d = 40 + (y * size + x) * 4;
    out[d] = rgba[s + 2]; out[d + 1] = rgba[s + 1]; out[d + 2] = rgba[s]; out[d + 3] = rgba[s + 3];
  }
  return out;
}

const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const images = sizes.map(s => ({ s, rgba: render(s) }));
const entries = images.map(i => dib(i.s, i.rgba));
const header = Buffer.alloc(6 + 16 * sizes.length);
header.writeUInt16LE(1, 2); header.writeUInt16LE(sizes.length, 4);
let offset = header.length;
sizes.forEach((s, i) => {
  const o = 6 + 16 * i;
  header[o] = s === 256 ? 0 : s; header[o + 1] = s === 256 ? 0 : s; header.writeUInt16LE(1, o + 4); header.writeUInt16LE(32, o + 6);
  header.writeUInt32LE(entries[i].length, o + 8); header.writeUInt32LE(offset, o + 12); offset += entries[i].length;
});
fs.writeFileSync(path.join(__dirname, 'icon.ico'), Buffer.concat([header, ...entries]));
fs.writeFileSync(path.join(__dirname, 'icon_256.rgba'), images.find(i => i.s === 256).rgba);
console.log('wrote icon.ico (' + sizes.join(', ') + ') and icon_256.rgba');
