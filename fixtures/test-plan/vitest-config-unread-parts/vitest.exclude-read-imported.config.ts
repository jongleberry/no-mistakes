import { defineConfig } from 'vitest/config'
import { excluded } from './vitest.patterns'

export default defineConfig({
  test: { exclude: [...excluded] },
})
