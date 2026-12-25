import shared from '@acme/vite-config'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  ...shared,
  test: { projects: [{ test: { name: 'unit', include: ['src/**/*.test.ts'] } }] },
})
