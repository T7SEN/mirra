// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

// The theme values live here until the UI owns a theme module; then this script reads that
// module instead, so the check always runs on the colors the app ships.

type Hex = `#${string}`;

interface Theme {
  name: string;
  base: Hex;
  surface: Hex;
  line: Hex;
  text: Hex;
  muted: Hex;
  accent: Hex;
  ok: Hex;
}

const THEMES: readonly Theme[] = [
  {
    name: "Mirage",
    base: "#0E0F17",
    surface: "#171927",
    line: "#262940",
    text: "#ECECF6",
    muted: "#8A8DA8",
    accent: "#8B7CFF",
    ok: "#5EE3B1",
  },
  {
    name: "Daylight",
    base: "#F6F6FB",
    surface: "#FFFFFF",
    line: "#E3E4EE",
    text: "#15162B",
    muted: "#5F6280",
    accent: "#6A5AE0",
    ok: "#1E9E6E",
  },
  {
    name: "OLED",
    base: "#000000",
    surface: "#0B0B12",
    line: "#1C1D2B",
    text: "#ECECF6",
    muted: "#7F82A0",
    accent: "#8B7CFF",
    ok: "#5EE3B1",
  },
  {
    name: "Dusk",
    base: "#120E16",
    surface: "#1C1622",
    line: "#2E2436",
    text: "#F2EAF2",
    muted: "#9C8AA3",
    accent: "#FF7AB8",
    ok: "#5EE3B1",
  },
  {
    name: "Aurora",
    base: "#0B1215",
    surface: "#131C20",
    line: "#223138",
    text: "#E6F2F3",
    muted: "#82989D",
    accent: "#4FD1C5",
    ok: "#8BE38F",
  },
];

// WCAG 2.2 AA: 4.5:1 for normal-size text (1.4.3), 3:1 for focus rings, dots and icons (1.4.11).
// The line color is decorative and never carries meaning alone, so it is not checked.
const TEXT_MIN = 4.5;
const NON_TEXT_MIN = 3;

type Color = "base" | "surface" | "text" | "muted" | "accent" | "ok";

interface Pair {
  fg: Color;
  bg: Color;
  min: number;
  // Themes where this pair never appears in the UI, so it is not checked there.
  skip?: readonly string[];
}

const PAIRS: readonly Pair[] = [
  { fg: "text", bg: "base", min: TEXT_MIN },
  { fg: "text", bg: "surface", min: TEXT_MIN },
  { fg: "muted", bg: "base", min: TEXT_MIN },
  { fg: "muted", bg: "surface", min: TEXT_MIN },
  // Labels on accent use the base color.
  { fg: "base", bg: "accent", min: TEXT_MIN },
  // The active nav item can show accent as text.
  { fg: "accent", bg: "base", min: TEXT_MIN },
  { fg: "accent", bg: "surface", min: TEXT_MIN },
  // Daylight's OK color fails as text, so Daylight uses it only for dots and icons.
  { fg: "ok", bg: "base", min: TEXT_MIN, skip: ["Daylight"] },
  { fg: "ok", bg: "surface", min: TEXT_MIN, skip: ["Daylight"] },
  // The focus ring and the running dot are accent; the status dots and icons are OK.
  { fg: "accent", bg: "base", min: NON_TEXT_MIN },
  { fg: "accent", bg: "surface", min: NON_TEXT_MIN },
  { fg: "ok", bg: "base", min: NON_TEXT_MIN },
  { fg: "ok", bg: "surface", min: NON_TEXT_MIN },
];

function channel(value: number): number {
  const s = value / 255;
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

function luminance(hex: Hex): number {
  const match = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  if (match === null) {
    throw new Error(`not a six-digit hex color: ${hex}`);
  }
  const [r, g, b] = [match[1], match[2], match[3]].map((part) => channel(parseInt(part ?? "", 16)));
  return 0.2126 * (r ?? 0) + 0.7152 * (g ?? 0) + 0.0722 * (b ?? 0);
}

function contrast(a: Hex, b: Hex): number {
  const la = luminance(a);
  const lb = luminance(b);
  const [hi, lo] = la >= lb ? [la, lb] : [lb, la];
  return (hi + 0.05) / (lo + 0.05);
}

let checked = 0;
let failures = 0;
for (const theme of THEMES) {
  for (const pair of PAIRS) {
    if (pair.skip?.includes(theme.name) === true) {
      continue;
    }
    checked += 1;
    // WCAG compares the exact ratio with the threshold, with no rounding first.
    const value = contrast(theme[pair.fg], theme[pair.bg]);
    const pass = value >= pair.min;
    if (!pass) {
      failures += 1;
    }
    const label = `${theme.name} ${pair.fg} on ${pair.bg}`.padEnd(28);
    console.log(`${pass ? "ok  " : "FAIL"} ${label} ${value.toFixed(2)}:1 (needs ${pair.min}:1)`);
  }
}

console.log(`${checked - failures} of ${checked} pairs pass`);
if (failures > 0) {
  process.exitCode = 1;
}
