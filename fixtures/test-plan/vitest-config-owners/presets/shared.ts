import { defineConfig } from 'vitest/config'

export const sharedConfig = defineConfig({
  test: { setupFiles: ['./vitest.setup.ts'], testTimeout: 10_000, hookTimeout: 5_000 },
})
