import { defineConfig } from 'vitest/config';
export default defineConfig({ test: { setupFiles: ['./alias/setup.js'] } });
