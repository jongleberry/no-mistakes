import { repositoryFolder } from '@acme/workspace-paths'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  root: repositoryFolder,
  test: { setupFiles: [fileURLToPath(new URL('./outside.setup.ts', import.meta.url))] },
})
