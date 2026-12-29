import { defineConfig } from 'vitest/config';
const base = { exclude: ['**/dist/**'] };
export default defineConfig(() => {
  return { test: { ...base } };
});
