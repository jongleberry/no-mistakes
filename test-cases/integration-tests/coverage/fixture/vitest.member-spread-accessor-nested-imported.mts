import { defineConfig } from 'vitest/config'
import { shared } from './vitest.member-spread-accessor-nested-imported-source'

const overrides = {
  get web() {
    return []
  },
}

const merged = {
  ...overrides,
  ...shared,
}

export default defineConfig({
  test: {
    projects: merged.web,
  },
})
