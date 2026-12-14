const profiles = { workers: { projects: [{ testDir: 'desktop' }] } }
profiles.workers.timeout = 5000
profiles.workers.workers = 2
profiles.workers.retries = 3
profiles.workers.metadata = { region: "test" }
export default profiles
