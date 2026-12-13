export * from './deadline-project'
export const web = { testDir: 'old' }
web.testDir = 'new'
const active = { projects: [{ testDir: 'old' }] }
active.projects = [{ testDir: 'new' }]
export { active as suite }
