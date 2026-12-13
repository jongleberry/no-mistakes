import { restored as profiles, unrelated } from './profiles'
const alias = profiles
const base = { ...alias, ...unrelated }
const mapping = { web: { testIgnore: '**/stale/**' }, ...base }
export default { ...mapping.web }
