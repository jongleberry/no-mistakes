import { defineWorkspace } from 'vitest/config'

const include = ['src/**/*.test.ts', 'client/src/**/*.test.ts']

export default defineWorkspace([{ root: '..', test: { name: 'unit', include } }])
