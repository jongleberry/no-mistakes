const NAMES = ['id', 'label', 'created_at'] as const
const EXPRESSIONS = { id: 'w.id', label: 'upper(w.label)' }

function format(name: string): string {
  return `w.${name}`
}

const quoted = (name: string) => `w."${name}"`

function chosen(alias: string, name: string): string {
  return name === 'label' ? `upper(${alias}.label) AS label` : `${alias}.${name}`
}

const parenthesized = (text: string) => {
  return `(${text})`
}

export const FORMATTED = NAMES.map(name => format(name)).join(', ')
export const QUOTED = NAMES.map(name => quoted(name)).join(', ')
export const CHOSEN = NAMES.map(name => chosen('w', name)).join(', ')
export const NESTED = NAMES.map(name => parenthesized(format(name))).join(', ')
export const FROM_KEYS = Object.keys(EXPRESSIONS).map(name => format(name)).join(', ')
export const FROM_VALUES = Object.values(EXPRESSIONS).map(text => parenthesized(text)).join(', ')

// The list that is formatted above stays readable by itself.
export const PLAIN = NAMES.join(', ')

export function insideFunction(): string {
  return NAMES.map(name => format(name)).join(', ')
}
