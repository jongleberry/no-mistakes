import { listTests } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export const generated = defineConfig({
  test: { include: listTests('checks') },
})

export default generated
