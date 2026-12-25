import { defineConfig } from 'vitest/config'
import { included } from './vitest.reexported-star'

export default defineConfig({
  test: { include: included },
})
