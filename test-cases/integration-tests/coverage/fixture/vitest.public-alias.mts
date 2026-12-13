import { defineConfig } from 'vitest/config'
import { configs } from './vitest.public-alias-source'
export default defineConfig({ ...configs.web })
