import { defineWorkspace } from 'vitest/config'

export default defineWorkspace([
  '../../packages/merge/vitest.config.ts',
  {
    root: '../..',
    test: {
      name: 'unit',
      include: ['src/**/*.test.ts'],
      setupFiles: ['./vitest.setup.ts'],
    },
  },
])
