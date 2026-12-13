import { restored, unrelated } from './profiles'
const mapping = { ...restored, ...unrelated }
export default { ...mapping.web }
