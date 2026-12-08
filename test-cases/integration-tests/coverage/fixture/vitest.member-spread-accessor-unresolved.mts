import { defineConfig } from 'vitest/config'
import { shared } from './vitest.member-spread-accessor-unresolved-source'

function empty() {
  return {}
}

const merged = {
  ['computedMethod']() {},
  ordinaryMethod() {},
  ...shared,
  get web() {
    return []
  },
  ...empty(),
}

export default defineConfig({
  test: {
    projects: merged.web,
  },
})
