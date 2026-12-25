import { defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from './vite.config'
import { withBase } from './presets/with-base'

const checks = withBase({ test: { name: 'checks', include: ['checks/**/*.check.ts'] } })

const heavyProject = () => {
  const heavy = mergeConfig(viteConfig, { test: { name: 'heavy', include: ['src/heavy.test.ts'] } })
  return heavy
}

export default defineConfig({ test: { projects: [checks, heavyProject()] } })
