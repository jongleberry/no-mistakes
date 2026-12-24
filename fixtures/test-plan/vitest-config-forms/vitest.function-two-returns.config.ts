import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => {
  if (mode === 'production') {
    return { build: { minify: true } }
  }
  return {
    test: {
      include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
      setupFiles: ['./vitest.setup.ts'],
    },
  }
})
