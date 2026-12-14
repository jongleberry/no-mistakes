const config = { testDir: 'browser', workers: 1, use: { headless: true } }
const alias = config
config.workers = 2
export default { ...config, use: { ...alias.use } }
