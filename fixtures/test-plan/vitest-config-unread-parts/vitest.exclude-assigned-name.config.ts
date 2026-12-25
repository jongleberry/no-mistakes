import { defineConfig } from 'vitest/config'

let excluded = ['src/legacy/**']
if (process.env.CI) excluded = [...excluded, 'src/private/**']

export default defineConfig({ test: { exclude: excluded } })
