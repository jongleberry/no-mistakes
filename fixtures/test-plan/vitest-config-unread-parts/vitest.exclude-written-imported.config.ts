import { excluded } from './vitest.excluded'
import { defineConfig } from 'vitest/config'

export default defineConfig(() => ({
  test: { exclude: [...excluded] },
}))
