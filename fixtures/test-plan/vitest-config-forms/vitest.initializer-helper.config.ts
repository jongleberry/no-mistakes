import { defineConfig } from 'vitest/config'

const include = ['src/**/*.test.ts']
const addChecks = (folder: string) => include.push(`${folder}/**/*.check.ts`)
const count = addChecks('checks')
const total = count + addChecks('tools')

export default defineConfig({
  test: { include, setupFiles: ['./vitest.setup.ts'], env: { TOTAL: String(total) } },
})
