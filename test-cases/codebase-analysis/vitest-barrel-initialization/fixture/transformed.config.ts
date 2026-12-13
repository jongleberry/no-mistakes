import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [{
    name: 'theme-registration',
    transform(code, id) {
      if (id.endsWith('/theme.json')) return code + "\nglobalThis.loaded = true"
    },
  }],
  test: { include: ['tests/*.test.ts'] },
})
