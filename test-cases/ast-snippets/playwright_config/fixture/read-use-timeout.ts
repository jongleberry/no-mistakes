const config = { testDir: 'browser', timeout: 30000, use: { headless: true } }
config.timeout = process.env.CI ? 60000 : 30000
export default { ...config, use: { ...config.use, baseURL: 'http://localhost:3000' } }
