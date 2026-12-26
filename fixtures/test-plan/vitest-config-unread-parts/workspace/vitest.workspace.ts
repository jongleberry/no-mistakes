import { defineWorkspace } from 'vitest/config'

const excluded = ['src/legacy/**']
excluded.push('src/private/**')

export default defineWorkspace([
  {
    root: '..',
    test: { name: 'unit', include: ['src/**/*.test.ts'], exclude: [...excluded] },
  },
])
