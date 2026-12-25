import { defineProject } from 'vitest/config'

const config = defineProject({
  test: { name: 'checks', include: ['src/heavy.test.ts'], setupFiles: ['./vitest.setup.ts'] },
})

config.test.include.push('checks/**/*.check.ts')

export default config
