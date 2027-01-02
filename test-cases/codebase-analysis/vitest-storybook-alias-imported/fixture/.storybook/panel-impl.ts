import { fileURLToPath } from 'node:url'

export function buildPanelAliases() {
  return [
    {
      find: '@/components/Panel',
      replacement: fileURLToPath(new URL('../mocks/panel-stub.tsx', import.meta.url)),
    },
  ]
}
