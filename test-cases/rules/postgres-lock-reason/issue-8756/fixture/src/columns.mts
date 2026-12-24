const NAMES = ['id', 'label', 'created_at'] as const
const KEYS = Object.keys({ id: true, label: true, created_at: true })
const EXPRESSIONS = { id: 'w.id', label: 'upper(w.label) AS label' }
const CHECKED = { id: 'w.id', label: 'w.label' } satisfies Record<string, string>

export const TEXT = 'id, label, created_at'
export const JOINED = NAMES.join(', ')
export const MAPPED = NAMES.map(name => `w.${name}`).join(', ')
export const FROM_KEYS = KEYS.join(', ')
export const FROM_VALUES = Object.values(EXPRESSIONS).join(', ')
export const FROM_CHECKED = Object.values(CHECKED).join(', ')
export const FROM_LITERAL = Object.values({ id: 'w.id', label: 'w.label' }).join(', ')
export const FROM_MAPPED_KEYS = Object.keys(EXPRESSIONS)
  .map(name => `w.${name}`)
  .join(', ')

export function fixed(): string {
  return NAMES.join(', ')
}

export const fixedArrow = () => NAMES.join(', ')

export function throughConstant(): string {
  const text = NAMES.join(', ')
  return text
}

export function aliased(alias: string): string {
  return NAMES.map(name => `${alias}.${name}`).join(', ')
}

export function defaultAlias(alias = 'w'): string {
  return NAMES.map(name => `${alias}.${name}`).join(', ')
}

export function optionalAlias(alias?: string): string {
  const prefix = alias ? `${alias}.` : ''
  return NAMES.map(name => `${prefix}${name}`).join(', ')
}

export function chosen(alias: string): string {
  return NAMES.map(name =>
    name === 'label' ? `upper(${alias}.label) AS label` : `${alias}.${name}`,
  ).join(', ')
}

function joinColumns(names: readonly string[], alias: string): string {
  return names.map(name => `${alias}.${name}`).join(', ')
}

export function nested(alias: string): string {
  return joinColumns(NAMES, alias)
}

export function literalList(alias: string): string {
  return [`${alias}.id`, `${alias}.label`].join(', ')
}
