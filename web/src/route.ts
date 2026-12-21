import { useEffect, useState } from 'react';

export type Page = 'world' | 'residents' | 'society' | 'economy' | 'chronicle' | 'lab';
export interface Route {
  page: Page;
  arg?: string;
}

export function parseHash(h: string): Route {
  const parts = h.replace(/^#\/?/, '').split('/');
  const page = (['world', 'residents', 'society', 'economy', 'chronicle', 'lab'].includes(parts[0]) ? parts[0] : 'world') as Page;
  return { page, arg: parts[1] || undefined };
}

export function go(page: Page, arg?: string | number) {
  location.hash = `#/${page}${arg != null ? `/${arg}` : ''}`;
}

export function useRoute(): Route {
  const [r, setR] = useState(() => parseHash(location.hash));
  useEffect(() => {
    const on = () => setR(parseHash(location.hash));
    window.addEventListener('hashchange', on);
    return () => window.removeEventListener('hashchange', on);
  }, []);
  return r;
}
