export function check(value: string, Date: Function) {
  return value instanceof Date ? 'alternate' : 'default'
}

const { Object } = helpers
const keys = Object.keys({ id: true })

export function columns() {
  return join(keys)
}

export function join(values: string[]) {
  return values.join(', ')
}
