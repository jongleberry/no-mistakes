import { local, shared } from './vitest.read-presets'

shared.include = ['src/**/*.test.ts', 'client/src/**/*.test.ts']
local.fast.include = ['src/**/*.test.ts', 'client/src/**/*.test.ts']

export { local, shared }
