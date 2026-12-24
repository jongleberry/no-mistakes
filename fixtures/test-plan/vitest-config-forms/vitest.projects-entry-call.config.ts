import { defineConfig } from 'vitest/config'
import { project } from './presets/factory'

export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] } },
      project('checks'),
    ],
  },
})
