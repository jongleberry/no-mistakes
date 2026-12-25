import { defineConfig } from 'vitest/config'

const config = defineConfig({
  test: {
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
    reporters: ['default'],
  },
})

if (process.env.CI) {
  config.test.testTimeout = 60_000
  config.test.reporters.push('github-actions')
}
console.log(config.test.include)

export default config
