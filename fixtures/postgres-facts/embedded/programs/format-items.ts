const fields = Object.keys({ title: true, total: true })

export function format(prefix: string, field: string) {
  return field === 'total' ? `count(*) AS ${field}` : `${prefix}${field}`
}

export function render(names: readonly string[], prefix: string) {
  return names.map(field => format(prefix, field)).join(', ')
}

export function columns() {
  return render(fields, 'i.')
}

export function literalPrefix() {
  return fields.map(field => format('p.', field)).join(', ')
}

export function validated(value: string) {
  if (!/^[a-z]+$/.test(value)) throw new Error('Invalid identifier')
  return value
}

export function guarded(value: Date | string) {
  return value instanceof Date ? 'expired' : validated(value)
}

export function supplied(pattern: RegExp, value: string) {
  if (!pattern.test(value)) throw new Error('Invalid identifier')
  return `SELECT ${value}`
}

export function optional(pattern: RegExp, value: string) {
  if (!pattern?.test(value)) throw new Error('Invalid identifier')
  return `SELECT ${value}`
}

const escaped = Object.keys({ id: true })
const copy = escaped
copy.push('other')

export function mutable() {
  return render(escaped, 't.')
}

export function forwarded(value: string) {
  if (!/abc/.test(value.trim())) throw new Error()
  return `SELECT ${value}`
}

export function otherTest(value: string) {
  if (!/abc/.exec(value)) throw new Error()
  return `SELECT ${value}`
}

export function computed(value: string) {
  return value.trim() instanceof Date ? 'first' : 'second'
}

export function partial(all: boolean, omit: Set<string>) {
  const selected = all ? fields : fields.filter(field => !omit.has(field))
  return render(selected, 'q.')
}

const captured = Object.keys({ count: true })

export function withCapture(all: boolean) {
  const selected = all ? captured : register(() => selected)
  return render(selected, 'q.')
}

export function leaked() {
  return render(captured, 'q.')
}

export function multilineClause(value: string) {
  const order = `ORDER BY
  id`
  const suffix = `${order} LIMIT 3`
  return `SELECT ${value} FROM items ${suffix}`
}
