import { defineConfig, mergeConfig } from 'vitest/config'
import react from '@vitejs/plugin-react'

const base = { plugins: [], server: { port: 4173 } }
base.plugins.push(react())
base.server.port = 4174

export default mergeConfig(
  base,
  defineConfig({
    test: {
      include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
      setupFiles: ['./vitest.setup.ts'],
    },
  }),
)
