import { createProject } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] } },
      createProject({ environment: 'node' }),
    ],
  },
})
