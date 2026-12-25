import { defineConfig } from 'vitest/config'
import { project } from './presets/factory'

export default defineConfig({
  test: {
    projects: [{ test: { name: 'checks', include: ['checks/**/*.check.ts'] } }, project('src')],
  },
})
