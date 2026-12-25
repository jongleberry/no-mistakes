import { defineConfig } from 'vitest/config'

const patterns = { server: ['src/**/*.test.ts'] }
patterns.server.push('checks/**/*.check.ts')

export default defineConfig({
  test: { include: patterns.server, setupFiles: ['./vitest.setup.ts'] },
})
