const profiles = { workers: { projects: [{ testDir: 'old' }] } }
profiles.workers.projects = [{ testDir: 'new' }]
profiles.workers.retries = 3
export default profiles
