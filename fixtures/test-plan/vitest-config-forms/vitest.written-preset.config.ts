import { defineConfig } from 'vitest/config'

const presets = {
  unit: { include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] },
}
presets.unit.include = ['src/**/*.test.ts', 'checks/**/*.check.ts']

export default defineConfig({ test: presets.unit })
