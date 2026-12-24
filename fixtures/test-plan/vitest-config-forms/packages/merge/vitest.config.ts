import { defineProject, mergeConfig } from 'vitest/config'
import viteConfig from '../../vite.config'

export default mergeConfig(
  viteConfig,
  defineProject({ test: { name: 'merge', include: ['checks/**/*.check.ts'] } }),
)
