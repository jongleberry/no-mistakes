import { preset, viaObject } from './factory'
import { printer } from './index'
const usingDefaults = preset({})
usingDefaults({})
const settings = { channel: printer, task: 'proof' }
const viaProperties = viaObject(settings)
const alias = viaProperties
alias({})
const unstable = { channel: printer, task: 'wrong' }
unstable.task = runtime()
const changed = viaObject(unstable)
changed({})
const unknown = viaObject({ channel: runtime(), task: 'wrong' })
unknown({})
