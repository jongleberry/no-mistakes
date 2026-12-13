const config = { projects: [{ testDir: 'old' }] }
config.projects[0].testDir = 'new'
config.projects[0].timeout = 500
export default config
