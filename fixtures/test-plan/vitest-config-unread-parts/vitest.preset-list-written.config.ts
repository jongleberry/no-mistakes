import { defineConfig } from 'vitest/config'
import { lists } from './vitest.written-presets'

export default defineConfig({ test: { include: lists.include } })
