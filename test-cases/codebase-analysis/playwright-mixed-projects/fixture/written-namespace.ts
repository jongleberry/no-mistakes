export const web = { testDir: 'old', testIgnore: '**/old/**' }
web.testDir = 'new'
const desktop = { projects: [{ testDir: 'old' }] }
const alias = desktop
alias.projects = [{ testDir: 'new' }]
export { desktop as renamed }
