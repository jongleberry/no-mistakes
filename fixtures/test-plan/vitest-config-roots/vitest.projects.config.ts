import { clientFolder } from '@acme/workspace-paths'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    projects: [
      { root: clientFolder, test: { name: 'client', include: ['src/**/*.test.ts'] } },
      { test: { name: 'scripts', include: ['scripts/**/*.test.ts'] } },
    ],
  },
})
