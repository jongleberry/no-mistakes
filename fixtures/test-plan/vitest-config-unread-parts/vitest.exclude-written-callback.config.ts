import { defineConfig } from 'vitest/config'

export default defineConfig(() => {
  const excluded = ['src/legacy/**']
  excluded.push('src/private/**')
  return { test: { exclude: [...excluded] } }
})
