import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => {
  const exclude = ['src/legacy/**']
  exclude.push('src/private/**')
  return { define: { MODE: mode }, test: { exclude } }
})
