import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

export default defineConfig({
  test: {
    projects: [
      {
        plugins: [storybookTest({ configDir: '.storybook' })],
        resolve: {
          alias: {
            '@/components/Panel': fileURLToPath(new URL('./mocks/panel-stub.tsx', import.meta.url)),
            '@/components/Card': path.resolve(__dirname, './mocks/card-stub.tsx'),
            '@/components/Banner': new URL('./mocks/banner-stub.tsx', import.meta.url).pathname,
          },
        },
        test: {
          name: 'stories',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
    ],
  },
})
