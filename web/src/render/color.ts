// Small colour toolkit for procedural art.

export type RGB = [number, number, number];

export function hex(h: string): RGB {
  const n = parseInt(h.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function css([r, g, b]: RGB, a = 1): string {
  return a >= 1 ? `rgb(${r | 0},${g | 0},${b | 0})` : `rgba(${r | 0},${g | 0},${b | 0},${a})`;
}

export function shade(c: string | RGB, f: number): string {
  const [r, g, b] = typeof c === 'string' ? hex(c) : c;
  if (f >= 0) return css([r + (255 - r) * f, g + (255 - g) * f, b + (255 - b) * f]);
  return css([r * (1 + f), g * (1 + f), b * (1 + f)]);
}

export function mix(a: string, b: string, t: number): string {
  const x = hex(a);
  const y = hex(b);
  return css([x[0] + (y[0] - x[0]) * t, x[1] + (y[1] - x[1]) * t, x[2] + (y[2] - x[2]) * t]);
}

export function toHex(c: string): string {
  if (c.startsWith('#')) return c;
  const m = c.match(/\d+(\.\d+)?/g);
  if (!m) return '#000000';
  return '#' + m.slice(0, 3).map((v) => Math.round(Number(v)).toString(16).padStart(2, '0')).join('');
}

export const SKIN = ['#F3D3B5', '#E8B98F', '#D19A6A', '#A86F46', '#7D4E2F', '#5A3622'];
export const HAIR = ['#2B2118', '#4A3222', '#7A4E2A', '#B5793C', '#D9B56A', '#8C3B2A', '#C9C4BC', '#EDEAE3'];
export const TOPS = ['#C2563E', '#3F6FA8', '#5E9A62', '#D9A441', '#7C5BA6', '#2F8C8C', '#E07B91', '#E9E1CF', '#3E4A61', '#B9763F', '#6AA7C9', '#9DB36B'];
export const BOTTOMS = ['#2F3A52', '#4B3A2E', '#59606B', '#2E2A27', '#6C5B45', '#36506B'];

export const PLASTER = ['#E9DCC0', '#CFDCC4', '#F0D9A8', '#E8C4BC', '#C7D7E4', '#DDC8E0', '#F2E6D0', '#D8BFA0'];
export const BRICK = ['#B5654D', '#A0563F', '#C47A5A', '#8E4E3D'];
export const ROOFS = ['#B9553F', '#6F4A3A', '#4E5D73', '#3F6E6A', '#8C3F37', '#5A4E66'];
