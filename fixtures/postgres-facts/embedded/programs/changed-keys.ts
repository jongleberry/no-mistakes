Object.keys = otherKeys
const keys = Object.keys({ id: true })

export function columns() {
  return join(keys)
}

export function join(values: string[]) {
  return values.join(', ')
}
