import { defineConfig } from 'vitest/config';
export default defineConfig({ test: { setupFiles: ['./a/setup.js'] } });
