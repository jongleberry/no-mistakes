const profiles = { ...overrides(), web: { projects: [{ testDir: 'restored' }] } }
export default { ...profiles.web }
