import path from 'node:path'

function configure(config: object): object
function configure(config: object) {
  return { ...config, resolve: { alias: { '@/card': path.resolve(__dirname, '../mocks/overload.js') } } }
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: configure,
}
