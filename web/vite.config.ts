import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    // The server only accepts requests addressed to itself, so the dev proxy rewrites Host and drops Origin.
    proxy: {
      '/api': { target: 'http://127.0.0.1:7878', changeOrigin: true, configure: (p: any) => p.on('proxyReq', (r: any) => r.removeHeader('origin')) },
      '/ws': { target: 'ws://127.0.0.1:7878', ws: true, changeOrigin: true, configure: (p: any) => p.on('proxyReqWs', (r: any) => r.removeHeader('origin')) },
    },
  },
  build: { target: 'es2020', chunkSizeWarningLimit: 900 },
  test: { environment: 'node' },
} as never);
