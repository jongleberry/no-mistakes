import { fileURLToPath } from 'node:url'

export function configureVite(cfg: { resolve: { alias: unknown[] } }) {
  cfg.resolve.alias.push({
    find: '@/components/Card',
    replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
  })
  return cfg
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: configureVite,
}
