import { defineConfig, type ConfigEnv } from 'vite'

export function viteConfig({ mode }: ConfigEnv) {
  return defineConfig({ define: { __MODE__: JSON.stringify(mode) } })
}
