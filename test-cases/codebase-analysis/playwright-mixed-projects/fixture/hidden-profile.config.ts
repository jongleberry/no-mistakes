import { restored } from './profiles'
const mapping = { ...restored, ...overrides() }
export default { ...mapping.web }
