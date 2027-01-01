import { defineConfig } from '@playwright/test'
const options = () => ({ storageState: 'session.data' })
const sharedUse = options()
function projects() {
  const options = 'unrelated'
  return [{ name: options, use: sharedUse }]
}
export default defineConfig({ testDir: 'e2e', projects: projects() })
