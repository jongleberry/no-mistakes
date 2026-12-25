import { defineConfig } from 'vitest/config'
import checks from './presets/written-other'

export default defineConfig({
  test: {
    projects: [checks, { test: { name: 'unit', include: ['src/**/*.test.ts'] } }],
  },
})
