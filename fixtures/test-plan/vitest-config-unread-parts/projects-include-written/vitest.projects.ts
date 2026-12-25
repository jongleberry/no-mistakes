const include = ['src/**/*.test.ts']
include.push('client/src/**/*.test.ts')

export default [{ root: '..', test: { name: 'unit', include } }]
