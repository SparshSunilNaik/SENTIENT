// Isometric projection helpers. World-screen units are pixels at zoom 1.

export const TW = 64;
export const TH = 32;
export const HALF_W = TW / 2;
export const HALF_H = TH / 2;
export const FLOOR = 19;

/** Screen position of tile-space point (x, y) (tile corners are integers). */
export function iso(x: number, y: number): [number, number] {
  return [(x - y) * HALF_W, (x + y) * HALF_H];
}

/** Inverse projection: screen → fractional tile coordinates. */
export function unIso(sx: number, sy: number): [number, number] {
  const a = sx / HALF_W;
  const b = sy / HALF_H;
  return [(a + b) / 2, (b - a) / 2];
}

export function hash(a: number, b = 0, c = 0): number {
  let h = (a * 374761393 + b * 668265263 + c * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = h ^ (h >>> 16);
  return (h >>> 0) / 4294967296;
}

export function pointInPoly(px: number, py: number, pts: [number, number][]): boolean {
  let inside = false;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
    const [xi, yi] = pts[i];
    const [xj, yj] = pts[j];
    if (yi > py !== yj > py && px < ((xj - xi) * (py - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}
