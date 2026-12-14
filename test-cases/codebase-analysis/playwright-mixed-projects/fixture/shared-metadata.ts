const smoke = { testDir: 'old' }
const profiles = { workers: { projects: [smoke], metadata: { smoke } } }
profiles.workers.metadata.smoke.testDir = 'new'
export default profiles
