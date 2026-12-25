import { defineConfig } from 'vitest/config'
import { included } from './vitest.patterns'

export default defineConfig({
  test: { include: included },
})
