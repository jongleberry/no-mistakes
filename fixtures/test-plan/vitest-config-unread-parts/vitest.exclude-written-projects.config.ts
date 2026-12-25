import { defineConfig } from 'vitest/config'

const excluded = ['src/legacy/**']
excluded.push('src/private/**')

export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', include: ['src/**/*.test.ts'], exclude: [...excluded] } },
      { test: { name: 'private', include: ['src/private/**/*.test.ts'] } },
    ],
  },
})
