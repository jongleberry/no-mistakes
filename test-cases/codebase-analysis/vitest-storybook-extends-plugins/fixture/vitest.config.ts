import { unrelated } from 'unrelated-plugin'

export default {
  test: {
    projects: [
      { extends: './vitest.base.ts', plugins: [unrelated()], test: { name: 'stories' } },
    ],
  },
}
