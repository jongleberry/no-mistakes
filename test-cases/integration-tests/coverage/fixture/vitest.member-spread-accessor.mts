import { defineConfig } from 'vitest/config'
import { shared } from './vitest.member-spread-accessor-source'

const merged = {
  ...shared,
  get web() {
    return []
  },
}

export default defineConfig({
  test: {
    projects: merged.web,
  },
})
