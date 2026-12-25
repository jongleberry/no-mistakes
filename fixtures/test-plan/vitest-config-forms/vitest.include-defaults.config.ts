import { configDefaults, defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    include: [...configDefaults.include, 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
})
