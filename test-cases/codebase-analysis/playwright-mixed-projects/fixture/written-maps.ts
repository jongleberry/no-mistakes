export const added = {}
added.web = { projects: [{ testDir: 'new' }] }
const edited = { web: { projects: [{ testDir: 'old' }] } }
const alias = edited
alias.web = { projects: [{ testDir: 'new' }] }
export { edited as renamed }
export default edited
export const scheduling = {}
scheduling.workers = { projects: [{ testDir: 'new' }] }
