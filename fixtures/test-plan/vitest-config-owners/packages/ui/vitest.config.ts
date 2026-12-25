import { sharedTests } from '@acme/vitest-config'
import { defineProject } from 'vitest/config'

export default defineProject({
  test: { name: 'ui', include: [...sharedTests] },
})
