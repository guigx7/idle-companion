/**
 * Draws the companion. The grids below are the only source of the mascot: this script turns them
 * into the app icon, the menu bar icon, the extension icons and the sprite used by the interface.
 * Run: node scripts/robot.mjs && pnpm tauri icon src-tauri/icons/source.png
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { deflateSync } from "node:zlib";

const COLORS = {
  k: "#1a1733", w: "#f5f7ff", l: "#c6cfe8", s: "#8e9ac0", v: "#14132b", V: "#262550",
  c: "#5ff2ff", y: "#ffc83d", Y: "#fff0b0", o: "#e08a1a",
};
// Left halves: the right side is the mirror, then light comes from the top left.
const FULL = `
.........kk
........kyy
........kyy
.........kk
..........s
...kkkkkkkk
..kwwwwwwww
..kwwwwwwww
..kwkkkkkkk
kkkwkvvvvvv
kykwkvvccvv
kykwkvvccvv
kykwkvvvvvv
kkkwkvvvvcv
..kwkvvvvvc
..kwkkkkkkk
..kllllllll
...kkkkkkkk
.....kwwwww
..kkkkwwwww
.kwwkwwwwyy
.klkkwwwwyy
.kkkkllllll
....kkkkkkk
....kssk...
....kkkk...`;
const HEAD = `
......kk
......ky
......kk
..kkkkkk
.kwwwwww
.kwkkkkk
kkwkvvvv
kywkvccv
kywkvccv
kkwkvvvv
.kwkvvvc
.kwkkkkk
.kllllll
..kkkkkk
....kwww
....kkkk`;

function sprite(half) {
  const rows = half.trim().split("\n").map((r) => [...r, ...[...r].reverse()]);
  const width = rows[0].length;
  return rows.map((row, y) => row.map((c, x) => {
    if (x >= width - 5 && c === "w") return "l";
    if (x >= width - 5 && c === "l") return "s";
    if (c === "y" && rows[y - 1]?.[x] === "k" && x < width / 2) return "Y"; // glint
    if (c === "y" && rows[y + 1]?.[x] === "k" && x >= width / 2) return "o";
    // A diagonal reflection on the visor.
    if (c === "v" && width > 16 && x + y >= 27 && x + y <= 28 && x > 13) return "V";
    return c;
  }));
}

const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

function png(width, height, pixel) {
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) raw.set(pixel(x, y), y * (width * 4 + 1) + 1 + x * 4);
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    let crc = ~0;
    for (const byte of body) { crc ^= byte; for (let k = 0; k < 8; k++) crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0); }
    out.writeUInt32BE(~crc >>> 0, body.length + 4);
    return out;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", header), chunk("IDAT", deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]);
}

const CLEAR = [0, 0, 0, 0];
const at = (grid, x, y) => { const c = grid[y]?.[x]; return c && c !== "." ? [...rgb(COLORS[c]), 255] : null; };

/** The app icon: the robot on a night-blue tile, in the shape macOS expects. */
function icon(size) {
  const robot = sprite(FULL);
  const CELL = 26, TILE = 824, EDGE = 100, N = 5; // superellipse exponent close to Apple's
  const left = 512 - (robot[0].length * CELL) / 2, top = 512 - (robot.length * CELL) / 2 + 6;
  const bands = ["#7a6bff", "#6554f5", "#5140dc", "#3e2fb8"].map(rgb);
  const stars = [[-3, 3], [24, 1], [-2, 17], [25, 12], [23, 21], [-4, 10]];
  const sample = (px, py) => {
    const nx = Math.abs((px - EDGE - TILE / 2) / (TILE / 2)), ny = Math.abs((py - EDGE - TILE / 2) / (TILE / 2));
    if (nx ** N + ny ** N > 1) return CLEAR;
    const x = Math.floor((px - left) / CELL), y = Math.floor((py - top) / CELL);
    const own = at(robot, x, y);
    if (own) return own;
    if (y === robot.length && x >= 2 && x < robot[0].length - 2) return [...rgb("#2c2090"), 255]; // ground shadow
    if (stars.some(([sx, sy]) => sx === x && sy === y)) return [...rgb("#b9b0ff"), 255];
    // Four flat bands joined by a checkerboard, like an old console sky.
    const t = ((py - EDGE) / TILE) * bands.length, band = Math.min(bands.length - 1, Math.floor(t));
    const mixed = t - band > 0.72 && (x + y) % 2 === 0;
    return [...bands[Math.min(bands.length - 1, band + (mixed ? 1 : 0))], 255];
  };
  const S = 3; // supersampling keeps the outer curve smooth
  return png(size, size, (x, y) => {
    const sum = [0, 0, 0, 0];
    for (let i = 0; i < S; i++) for (let j = 0; j < S; j++) {
      const p = sample(((x + (i + 0.5) / S) * 1024) / size, ((y + (j + 0.5) / S) * 1024) / size);
      for (let k = 0; k < 3; k++) sum[k] += p[k] * p[3];
      sum[3] += p[3];
    }
    return sum[3] ? [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3], sum[3] / (S * S)].map(Math.round) : CLEAR;
  });
}

/** Small sizes use the head alone, on whole pixels. */
const small = (scale) => {
  const head = sprite(HEAD);
  return png(16 * scale, 16 * scale, (x, y) => at(head, Math.floor(x / scale), Math.floor(y / scale)) ?? CLEAR);
};

/** macOS paints template icons with the menu bar's own colour: only the shape matters. */
const template = (scale) => {
  const head = sprite(HEAD);
  return png(18 * scale, 18 * scale, (x, y) => {
    const c = head[Math.floor(y / scale) - 1]?.[Math.floor(x / scale) - 1];
    return c && c !== "." && c !== "v" ? [0, 0, 0, 255] : CLEAR;
  });
};

const here = new URL("..", import.meta.url).pathname;
const icons = `${here}src-tauri/icons`, extension = `${here}../browser-extension/static/icons`;
mkdirSync(icons, { recursive: true });
writeFileSync(`${icons}/source.png`, icon(1024));
writeFileSync(`${icons}/tray.png`, template(2));
for (const scale of [1, 2, 3]) writeFileSync(`${extension}/${16 * scale}.png`, small(scale));
writeFileSync(`${extension}/128.png`, icon(128));

/** One path per colour, so the interface can move the eyes and light the antenna. */
const paths = (grid) => {
  const out = {};
  grid.forEach((row, y) => row.forEach((c, x) => {
    if (c === "." || (x > 0 && row[x - 1] === c)) return;
    let w = 1;
    while (row[x + w] === c) w++;
    out[c] = `${out[c] ?? ""}M${x} ${y}h${w}v1h-${w}z`;
  }));
  return out;
};
writeFileSync(`${here}src/components/robot-sprite.ts`, `// Generated by scripts/robot.mjs.
export const COLORS: Record<string, string> = ${JSON.stringify(COLORS)};
export const FULL: Record<string, string> = ${JSON.stringify(paths(sprite(FULL)))};
export const HEAD: Record<string, string> = ${JSON.stringify(paths(sprite(HEAD)))};
`);
