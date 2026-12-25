import { defineConfig } from 'vitest/config'

const excluded = ['src/legacy/**']
excluded.push('src/private/**')

export default defineConfig(() => {
  const excluded = ['src/legacy/**']
  return { test: { exclude: excluded } }
})
