import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

export default defineConfig({
  resolve: {
    alias: [
      {
        find: '@/components/Card',
        replacement: fileURLToPath(new URL('./mocks/card-stub.tsx', import.meta.url)),
      },
    ],
  },
  test: {
    projects: [
      {
        extends: true,
        plugins: [storybookTest({ configDir: '.storybook' })],
        resolve: {
          alias: [
            {
              find: /^@\/components\/Banner$/,
              replacement: new URL('./mocks/banner-stub.tsx', import.meta.url).pathname,
            },
            {
              find: /^@\/tag/,
              replacement: path.resolve(__dirname, './mocks/tag-stub.tsx'),
            },
          ],
        },
        test: {
          name: 'stories',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
    ],
  },
})
