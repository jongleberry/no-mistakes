import { defineConfig } from 'vitest/config'

function readSetupFiles() {
  return ['./setup.ts']
}

export default defineConfig({
  test: {
    projects: [
      {
        test: {
          name: 'unit',
          root: './unit',
          setupFiles: readSetupFiles(),
        },
      },
    ],
  },
})
