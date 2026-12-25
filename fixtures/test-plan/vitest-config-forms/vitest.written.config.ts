import { defineConfig } from 'vitest/config'

const config = defineConfig({
  test: { include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] },
})

if (process.env.ALL) config.test.include.push('checks/**/*.check.ts')

export default config
