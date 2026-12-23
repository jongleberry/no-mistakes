// Each form has its own list, so one that may change its list hides no other.
const HIDDEN = new Set(['label'])
const FILTERED_NAMES = ['id', 'label', 'created_at'] as const

export const FILTERED = FILTERED_NAMES.filter(name => !HIDDEN.has(name)).join(', ')

function format(name: string): string {
  return `w.${name}`
}

const FORMATTED_NAMES = ['id', 'label'] as const
export const FORMATTED = FORMATTED_NAMES.map(name => format(name)).join(', ')

const CHANGED: Record<string, string> = { id: 'w.id' }
CHANGED.label = 'w.label'
export const FROM_CHANGED = Object.values(CHANGED).join(', ')

const HANDED_ON = { id: 'w.id' }
register(HANDED_ON)
export const FROM_HANDED_ON = Object.values(HANDED_ON).join(', ')

function register(columns: Record<string, string>) {
  columns.label = 'w.label'
}

export const FROM_UNKNOWN_VALUE = Object.values({ id: 'w.id', label: format('label') }).join(', ')

export const FROM_NUMBERS = Object.values({ id: 1, label: 2 }).join(', ')

const EXTENDED = ['id', 'label']
function extend(names: string[]): string {
  names.push('created_at')
  return names.join(', ')
}

export function extended(): string {
  return extend(EXTENDED)
}

export function extendedList(alias: string): string {
  return EXTENDED.map(name => `${alias}.${name}`).join(', ')
}

const KEPT = ['id', 'label']
let kept: string[] = []
function keep(names: string[]): string {
  kept = names
  return names.join(', ')
}

export function keptList(alias: string): string {
  keep(KEPT)
  kept.push('created_at')
  return KEPT.map(name => `${alias}.${name}`).join(', ')
}

const ARGUMENTS = ['id', 'label']
function throughArguments(names: string[]): string {
  arguments[0].push('created_at')
  return names.join(', ')
}

export function argumentsList(alias: string): string {
  throughArguments(ARGUMENTS)
  return ARGUMENTS.map(name => `${alias}.${name}`).join(', ')
}

const PUSHED = ['id', 'label']
PUSHED.push('created_at')

export function pushed(alias: string): string {
  return PUSHED.map(name => `${alias}.${name}`).join(', ')
}

export const EXPORTED = ['id', 'label']

export function fromExported(alias: string): string {
  return EXPORTED.map(name => `${alias}.${name}`).join(', ')
}

const CALLED = ['id', 'label'] as const

export function callsInCallback(alias: string): string {
  return CALLED.map(name => `${alias}.${format(name)}`).join(', ')
}

const INDEXED = ['id', 'label'] as const

export function withIndex(alias: string): string {
  return INDEXED.map((name, index) => `${alias}.${name} AS c${index}`).join(', ')
}

const BLOCK = ['id', 'label'] as const

export function blockBody(alias: string): string {
  return BLOCK.map(name => {
    return `${alias}.${name}`
  }).join(', ')
}

const NAMED = ['id', 'label'] as const

export function namedCallback(): string {
  return NAMED.map(format).join(', ')
}

export function givenNames(names: string[], alias: string): string {
  return names.map(name => `${alias}.${name}`).join(', ')
}

const NAMES = ['id', 'label', 'created_at'] as const

export function shadowed(alias: string): string {
  const NAMES = [alias]
  NAMES.push('label')
  return NAMES.join(', ')
}

const SEPARATED = ['id', 'label'] as const

export function unknownSeparator(separator: string): string {
  return SEPARATED.join(separator)
}

export function aliased(alias: string): string {
  return NAMES.map(name => `${alias}.${name}`).join(', ')
}

export const FROM_NUMBER_KEYS = Object.values({ 2: 'w.id', 1: 'w.label' }).join(', ')
