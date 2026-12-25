import { defineConfig } from 'vitest/config'
import { withBase } from './presets/with-base'

const unitProject = () => withBase({ test: { name: 'unit', include: ['src/**/*.test.ts'] } })

export default defineConfig({
  test: {
    projects: [unitProject()],
  },
})
