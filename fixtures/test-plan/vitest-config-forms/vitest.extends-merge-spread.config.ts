import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    projects: [
      {
        extends: './presets/spread-base.ts',
        test: {
          name: 'unit',
          include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
          setupFiles: ['./vitest.setup.ts'],
        },
      },
    ],
  },
})
