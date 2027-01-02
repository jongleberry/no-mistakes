import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const spec = {
  find: '@/components/Card',
  replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
}

export const raw = readFileSync(spec.replacement, 'utf8')

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
}
