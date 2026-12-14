const withName = config => ({ ...config, name: 'web' })
export default withName({ testDir: process.env.TEST_DIR ?? 'tests' })
