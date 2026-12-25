import { defineConfig } from 'vitest/config'

const excluded = ['src/legacy/**']
const reporters = ['default']
reporters.push('junit')

export default defineConfig(() => ({
  test: { exclude: [...excluded], reporters },
}))
