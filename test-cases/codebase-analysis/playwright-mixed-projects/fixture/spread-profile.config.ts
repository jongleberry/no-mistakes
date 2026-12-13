import { restored } from './profiles'
const mapping = { web: { testIgnore: '**/stale/**', projects: [{ testDir: 'stale' }] }, ...restored }
export default { ...mapping.web }
