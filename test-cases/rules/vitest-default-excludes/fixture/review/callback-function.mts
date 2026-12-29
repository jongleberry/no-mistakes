import { defineProject as project } from 'vitest/config';
const base = { exclude: ['**/.git/**', '**/node_modules/**'] };
export default project(function () {
  return { test: { exclude: [], ...base } };
});
