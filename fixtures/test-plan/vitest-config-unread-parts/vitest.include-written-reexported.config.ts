import { defineConfig } from 'vitest/config'
import { included } from './vitest.reexported-lists'

export default defineConfig({
  test: { include: included },
})
