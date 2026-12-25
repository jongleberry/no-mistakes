import { createProject, sharedTests } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    projects: [
      {
        test: {
          name: 'checks',
          include: [...sharedTests, 'checks/**/*.check.ts'],
          setupFiles: ['./vitest.setup.ts'],
        },
      },
      createProject({ environment: 'node' }),
    ],
  },
})
