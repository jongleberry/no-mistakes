import { fixtureGlob } from '@workspace/testing'

export default {
  test: {
    exclude: ['**/*.integration.test.ts', fixtureGlob],
  },
}
