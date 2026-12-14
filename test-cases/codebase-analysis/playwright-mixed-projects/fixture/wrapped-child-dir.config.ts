const withName = config => ({ ...config, name: 'web' })
export default withName({ projects: [{ testDir: process.env.TEST_DIR }] })
