const config = { projects: [{ testDir: 'old' }] }
config.projects[0].timeout = 500
config.projects[0].testDir = 'new'
export default config
