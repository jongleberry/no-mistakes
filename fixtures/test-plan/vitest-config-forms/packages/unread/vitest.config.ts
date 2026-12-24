import { defineProject } from 'vitest/config'

export default defineProject(({ mode }) => {
  if (mode === 'ci') return { test: { include: ['ci/**/*.check.ts'] } }
  return { test: { include: ['checks/**/*.check.ts'] } }
})
