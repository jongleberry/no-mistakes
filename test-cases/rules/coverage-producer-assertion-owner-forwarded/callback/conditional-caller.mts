import * as api from './conditional-export.mts'

function invoke(callback: () => void) { callback() }

export function namespaceConditional() {
  invoke(api.check)
}
