import { defineConfig } from 'vitest/config'
import { checksProject } from './presets/projects'

const unitProject = () => ({
  test: { name: 'unit', include: ['src/**/*.test.ts'] },
})

export default defineConfig({
  test: {
    projects: [unitProject(), checksProject()],
  },
})
