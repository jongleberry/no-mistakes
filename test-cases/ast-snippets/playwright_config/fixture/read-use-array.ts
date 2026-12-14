const config = { testDir: 'browser', timeout: 30000, use: { headless: true } }
const alias = config
alias.timeout = 60000
export default { ...config, metadata: { settings: [config.use] } }
