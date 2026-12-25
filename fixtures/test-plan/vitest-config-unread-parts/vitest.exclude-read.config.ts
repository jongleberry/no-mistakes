import { defineConfig } from 'vitest/config'

const excluded = ['src/legacy/**']
console.log(excluded.length)

export default defineConfig(() => ({
  test: { exclude: [...excluded] },
}))
