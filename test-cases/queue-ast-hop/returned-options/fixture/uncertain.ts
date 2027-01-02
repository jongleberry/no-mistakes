import { prepare, printer } from './index'
const preview = prepare({ channel: printer })
preview({})
const changed = prepare({ channel: printer, task: 'wrong', ...overrides })
changed({})
const open = prepare({ ...overrides, channel: printer })
open({})
const closed = prepare({ ...overrides, task: 'poster', channel: printer })
closed({})
const unknown = prepare({ channel: printer, task: runtime() })
unknown({})
function shadow(prepare) {
  const fake = prepare({ channel: printer, task: 'wrong' })
  fake({})
}
