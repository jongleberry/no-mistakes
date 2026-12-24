import { defineConfig } from 'vitest/config'

export function createPreset(options: { environment: string }) {
  return defineConfig({
    test: { environment: options.environment, setupFiles: ['./vitest.setup.ts'] },
  })
}
