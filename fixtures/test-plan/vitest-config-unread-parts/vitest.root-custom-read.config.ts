import { defineConfig } from 'vitest/config'

export default defineConfig({
  root: 'client',
  test: { include: ['checks/**/*.check.ts'], setupFiles: ['../vitest.setup.ts'] },
})
