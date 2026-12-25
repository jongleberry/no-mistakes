import { excluded, included } from './vitest.base-lists'

included.push('client/src/**/*.test.ts')
excluded.push('src/private/**')

export { excluded, included }
