import { clientFolder } from '@acme/workspace-paths'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  root: clientFolder,
  test: { include: ['checks/**/*.check.ts'], setupFiles: ['./vitest.setup.ts'] },
})
