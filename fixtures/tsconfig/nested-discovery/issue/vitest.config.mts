import { resolve } from 'node:path'
import { defineConfig } from 'vitest/config'
export default defineConfig({ test: { projects: [
  { extends: true, resolve: { alias: { '@': resolve(process.cwd(), 'web') } }, test: { name: 'it', include: ['it/**/*.test.mts'] } },
] } })
