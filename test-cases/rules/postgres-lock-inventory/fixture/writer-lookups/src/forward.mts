import { suffix, decorate } from './catalog.mts'
import { identity, trailing } from './extra.mts'

export function zone(item) { return decorate(item) }
export function forwarded() { return suffix() }

export function throughOption(ref) {
  return client().items.fetch(ref, { suffix: trailing })
}

export function throughAlias() {
  const alias = trailing
  return identity(alias)
}
