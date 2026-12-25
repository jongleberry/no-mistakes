import { defineConfig } from 'vitest/config'
import { excluded } from './vitest.reexported-lists'

export default defineConfig({
  test: { exclude: excluded },
})
