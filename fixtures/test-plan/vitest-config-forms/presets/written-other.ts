import { defineProject } from 'vitest/config'

const config = defineProject({
  test: { name: 'checks', include: ['checks/**/*.check.ts'], setupFiles: ['./vitest.setup.ts'] },
})

if (process.env.CI) config.test.testTimeout = 60_000

export default config
