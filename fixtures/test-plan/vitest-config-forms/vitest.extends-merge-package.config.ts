import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    projects: [{ extends: './presets/package-base.ts', root: '.', test: { name: 'checks' } }],
  },
})
