import { defineConfig } from 'vitest/config'

const excluded = ['src/legacy/**']
excluded.push('src/private/**')

export default defineConfig(() => ({
  test: { include: ['client/checks/**/*.check.ts'], exclude: excluded },
}))
