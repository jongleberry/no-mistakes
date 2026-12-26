import { defineWorkspace } from 'vitest/config'

const include = ['src/**/*.test.ts']
include.push('client/src/**/*.test.ts')

export default defineWorkspace([{ root: '..', test: { name: 'unit', include } }])
