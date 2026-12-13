function withName(config) {
  return { ...config, name: 'web' }
}
const config = { name: 'mobile', projects: [{ testDir: 'old' }] }
config.projects = [{ testDir: 'new' }]
export default withName(config)
