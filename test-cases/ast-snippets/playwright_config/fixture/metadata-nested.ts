const config = { testDir: 'browser', metadata: { env: { region: 'ci' } } }
const alias = config.metadata
alias.env.region = 'local'
export default config
