import { defineConfig, defineProject } from 'vitest/config'

export default defineConfig({
  test: {
    setupFiles: ['./vitest.setup.ts'],
    projects: [
      { extends: true, test: { name: 'unit', include: ['src/**/*.test.ts'] } },
      defineProject({ test: { name: 'checks', include: ['checks/**/*.check.ts'] } }),
    ],
  },
})
