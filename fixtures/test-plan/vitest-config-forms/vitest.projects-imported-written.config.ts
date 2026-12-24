import { defineConfig } from 'vitest/config'
import checks from './presets/written-project'

export default defineConfig({
  test: {
    projects: [checks, { test: { name: 'unit', include: ['src/**/*.test.ts'] } }],
  },
})
