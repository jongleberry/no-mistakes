import { createBase } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => createBase({ environment: 'node', mode }))
