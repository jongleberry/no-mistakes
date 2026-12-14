const smoke = { testDir: 'old' }
const profiles = { workers: { projects: [smoke], metadata: { smoke } } }
const alias = profiles.workers
update(alias.metadata)
export { profiles }
