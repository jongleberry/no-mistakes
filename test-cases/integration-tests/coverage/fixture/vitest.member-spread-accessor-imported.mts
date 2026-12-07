import { defineConfig } from 'vitest/config'
import { shared } from './vitest.member-spread-accessor-imported-source'

const merged = {
  get web() {
    return []
  },
  ...shared,
}

export default defineConfig({
  test: {
    projects: merged.web,
  },
})
