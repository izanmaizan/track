import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://openstrack.vercel.app',
  vite: { server: { fs: { allow: ['..'] } } },
});
