const defineConfig = config => ({ ...config, name: 'web' })
export default defineConfig({ name: 'mobile', projects: [{ testDir: 'old' }] })
