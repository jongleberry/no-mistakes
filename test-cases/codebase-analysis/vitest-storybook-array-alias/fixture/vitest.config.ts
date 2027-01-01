import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

export default defineConfig({
  test: {
    projects: [
      {
        plugins: [storybookTest({ configDir: '.storybook' })],
        resolve: {
          alias: [
            {
              find: '@/components/Card',
              replacement: fileURLToPath(new URL('./mocks/card-stub.tsx', import.meta.url)),
            },
            {
              find: /^@\/components\/Banner$/,
              replacement: fileURLToPath(new URL('./mocks/banner-stub.tsx', import.meta.url)),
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
