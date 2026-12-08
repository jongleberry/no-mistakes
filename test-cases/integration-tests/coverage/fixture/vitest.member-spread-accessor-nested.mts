import { defineConfig } from 'vitest/config'
import { shared } from './vitest.member-spread-accessor-nested-source'

const overrides = {
  get web() {
    return []
  },
}

const merged = {
  ...shared,
  ...overrides,
}

export default defineConfig({
  test: {
    projects: merged.web,
  },
})
