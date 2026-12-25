import { defineConfig } from 'vitest/config'
import { withBase } from './presets/with-base'

export default defineConfig({
  test: {
    projects: [withBase({ test: { name: 'unit', include: ['src/**/*.test.ts'] } })],
  },
})
