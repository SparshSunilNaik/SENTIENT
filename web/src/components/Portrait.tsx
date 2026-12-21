import { useEffect, useRef } from 'react';
import type { Look } from '../api';
import { paintPortrait } from '../render/sprites';

export default function Portrait({ look, mood = 0, size = 72 }: { look: Look; mood?: number; size?: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    c.getContext('2d', { willReadFrequently: true });
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    c.width = size * dpr;
    c.height = size * dpr;
    paintPortrait(c, look, mood);
  }, [look, mood, size]);
  return <canvas ref={ref} style={{ width: size, height: size }} aria-hidden />;
}
