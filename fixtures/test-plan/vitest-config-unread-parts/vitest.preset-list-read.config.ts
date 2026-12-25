import { defineConfig } from 'vitest/config'
import { lists } from './vitest.read-presets'

export default defineConfig({ test: { include: lists.include } })
