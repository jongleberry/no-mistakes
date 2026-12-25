import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    ...(process.env.CI ? { include: ['src/**'] } : {}),
    projects: [{ test: { name: 'unit', include: ['src/**/*.test.ts'] } }],
  },
})
