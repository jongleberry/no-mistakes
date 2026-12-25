import { clientFolder } from '@acme/workspace-paths'
import { sharedTests } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    projects: [
      {
        test: {
          name: 'unit',
          include: [...sharedTests, 'src/**/*.test.ts'],
          setupFiles: ['./vitest.setup.ts'],
        },
      },
      { test: { name: 'browser', include: ['e2e/**/*.spec.ts'] } },
      { root: clientFolder, test: { name: 'client', include: ['src/**/*.test.ts'] } },
    ],
  },
})
