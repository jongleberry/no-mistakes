import { scheduling } from './written-maps'
const mapping = { workers: { projects: [{ testDir: 'old' }] }, ...scheduling }
export default { ...mapping.workers }
