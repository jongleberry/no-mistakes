import { defineConfig } from 'vitest/config'
import { excluded } from './vitest.reexported-star'

export default defineConfig({
  test: { exclude: excluded },
})
