const profiles = {}
profiles.web = true
const stable = { web: { projects: [{ testDir: 'restored' }], testIgnore: '**/current/**' } }
export { stable as profiles }
const forwarded = {}
forwarded.web = false
export { restored as forwarded } from './profiles'
const imported = {}
imported.web = false
import { restored as original } from './profiles'
export { original as imported }
