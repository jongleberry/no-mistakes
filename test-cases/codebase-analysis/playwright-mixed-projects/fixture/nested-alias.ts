const profiles = { timeout: { projects: [{ testDir: 'old' }] } }
const alias = profiles.timeout
alias.projects[0].testDir = 'new'
alias.timeout = 5000
export { profiles as named }
