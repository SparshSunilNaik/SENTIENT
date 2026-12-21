// Typed access to the local SENTIENT server. All simulation outcomes come from here;
// the UI never invents state.

export type Look = [number, number, number, number, number, number];

export interface BuildingInfo {
  id: number;
  kind: string;
  label: string;
  name: string;
  street: string;
  x: number;
  y: number;
  w: number;
  h: number;
  floors: number;
  facing: 'North' | 'East' | 'South' | 'West';
  door: [number, number];
  access: [number, number];
  style: number;
  units: number;
  business: number | null;
  open: boolean | null;
  blocked: boolean;
  district?: string;
  construction?: { target: string; name: string; started: number; finish: number; reason: string } | null;
}

export interface CitizenInfo {
  id: number;
  name: string;
  first: string;
  age: number;
  active: boolean;
  look: Look;
  household: number;
  occupation: string;
}

export interface WorldStatic {
  town: string;
  seed: string;
  width: number;
  height: number;
  tiles: string;
  decor: [number, number, string][];
  buildings: BuildingInfo[];
  citizens: CitizenInfo[];
  districts?: { name: string; x: number; y: number; buildings: number }[];
}

export interface Clock {
  tick: number;
  day: number;
  hour: number;
  minute: number;
  weekday: string;
  season: string;
  dayOfSeason: number;
  year: number;
  label: string;
  date: string;
  minuteOfDay: number;
}

export interface SimEvent {
  id: number;
  tick: number;
  day: number;
  kind: string;
  label?: string;
  importance: number;
  actors: number[];
  building: number | null;
  business: number | null;
  amount: number | null;
  text: string;
}

export interface TalkLine {
  tick: number;
  a: number;
  b: number;
  building: number | null;
  tone: string;
  line: string;
}

/** [id, x, y, activityCode, flags, mood(0-4), insideBuilding(-1)] */
export type CitizenFrame = [number, number, number, number, number, number, number];

export interface Frame {
  tick: number;
  clock: Clock;
  daylight: number;
  weather: { kind: string; temp: number; intensity: number };
  c: CitizenFrame[];
  occ: number[];
  open: number[];
  talk: TalkLine[];
  pop: number;
  paused: boolean;
  speed: number;
  tps: number;
  mode: Mode;
  world: string;
  events: SimEvent[];
  buildingsVersion: number;
}

export type Mode = 'Observer' | 'Experiment' | 'God';

export const FLAG_TRAVEL = 1;
export const FLAG_HIDDEN = 2;
export const FLAG_TALKING = 4;
export const FLAG_ASLEEP = 8;
export const FLAG_CHILD = 16;
export const FLAG_TEEN = 32;
export const FLAG_ELDER = 64;

export const ACTIVITY_LABELS = [
  'Idle', 'Sleeping', 'Eating at home', 'Eating out', 'Buying groceries', 'Working',
  'Socialising', 'Visiting a friend', 'Enjoying leisure', 'Relaxing at home', 'Looking for work', 'Meeting a friend',
  'At school', 'At a club meeting', 'Studying', 'Trying to make amends', 'Playing',
];

export const SPEED_LABELS = ['1×', '4×', '15×', '60×', '240×', '1200×'];

export class ApiError extends Error {}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  let res: Response;
  try {
    res = await fetch(path, init);
  } catch {
    throw new ApiError('The SENTIENT server is not reachable. Start it with run-sentient.cmd, then reload.');
  }
  const text = await res.text();
  let body: any;
  try {
    body = text ? JSON.parse(text) : null;
  } catch {
    body = null;
  }
  if (!res.ok) throw new ApiError(body?.error ?? `Request failed (${res.status})`);
  return body as T;
}

export const get = <T>(path: string) => request<T>(path);
export const post = <T>(path: string, body?: unknown) =>
  request<T>(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body ?? {}) });

export function money(cents: number | null | undefined): string {
  if (cents == null) return '—';
  const neg = cents < 0;
  const d = Math.floor(Math.abs(cents) / 100);
  return `${neg ? '-' : ''}$${d.toLocaleString('en-US')}`;
}

export function pct(x: number, digits = 0): string {
  return `${(x * 100).toFixed(digits)}%`;
}

export function dayLabel(day: number): string {
  return `Day ${day + 1}`;
}
