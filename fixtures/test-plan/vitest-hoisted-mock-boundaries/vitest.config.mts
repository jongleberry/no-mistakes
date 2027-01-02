import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    projects: [
      {
        test: {
          name: 'unit',
          include: ['tests/unit/**/*.test.ts', 'tests/unit/**/*.test-d.ts', 'tests/shared/**/*.test.ts'],
          setupFiles: ['./setup.ts'],
        },
      },
      {
        test: {
          name: 'unmocked',
          include: ['tests/shared/**/*.test.ts', 'tests/unmocked/**/*.test.ts'],
        },
      },
      {
        test: {
          name: 'with-global-setup',
          include: ['tests/global/**/*.test.ts'],
          globalSetup: ['./global-setup.ts'],
        },
      },
      {
        test: {
          name: 'with-setup-bypass',
          include: ['tests/setup-bypass/**/*.test.ts'],
          setupFiles: ['./setup-bypass.ts'],
        },
      },
      {
        test: {
          name: 'with-setup-global-bypass',
          include: ['tests/setup-global-bypass/**/*.test.ts'],
          setupFiles: ['./setup/global-bypass-setup.ts'],
        },
      },
    ],
  },
})
