import { defineConfig } from 'vitest/config'

const base = { globals: true }
if (process.env.ALL) Object.assign(base, { include: ['checks/**/*.check.ts'] })

export default defineConfig({
  test: { setupFiles: ['./vitest.setup.ts'], ...base },
})
