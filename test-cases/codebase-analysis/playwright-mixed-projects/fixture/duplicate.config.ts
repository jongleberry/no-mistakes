const withName = config => ({ ...config, name: 'web' })
export default withName({ name: 'mobile', projects: [{ testDir: 'old' }] })
