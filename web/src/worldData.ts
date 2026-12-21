// Static world description (map, buildings, residents), refreshed when the world changes.
import { useEffect, useSyncExternalStore } from 'react';
import { get, type WorldStatic } from './api';
import { live } from './live';

let current: WorldStatic | null = null;
let error: string | null = null;
let loadedFor = '';
const listeners = new Set<() => void>();

export async function reloadWorld() {
  try {
    current = await get<WorldStatic>('/api/world');
    error = null;
  } catch (e) {
    error = (e as Error).message;
  }
  listeners.forEach((l) => l());
}

export function useWorld(): { world: WorldStatic | null; error: string | null } {
  const world = useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => {
        listeners.delete(l);
      };
    },
    () => current,
  );
  useEffect(() => {
    // Reload when the active world, the number of buildings or residents changes.
    return live.subscribe(() => {
      const f = live.frame;
      if (!f) return;
      const key = `${f.world}:${f.buildingsVersion}:${f.c.length > 0 ? Math.max(...f.c.map((c) => c[0])) : 0}`;
      if (key !== loadedFor) {
        loadedFor = key;
        reloadWorld();
      }
    });
  }, []);
  return { world, error };
}

export function citizenName(id: number): string {
  return current?.citizens[id]?.name ?? `Resident ${id}`;
}

export function buildingName(id: number | null | undefined): string {
  if (id == null) return '';
  return current?.buildings[id]?.name ?? '';
}
