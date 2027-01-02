const fields = Object.keys({ code: true, label: true })

function format(prefix: string, field: string) {
  return field === 'label' ? `${prefix}title AS label` : `${prefix}${field}`
}

function list(names: readonly string[], alias?: string) {
  const prefix = alias ? `${alias}.` : ''
  return names.map(name => format(prefix, name)).join(', ')
}

export function columns(alias?: string) {
  return list(fields, alias)
}

export function partial(all: boolean, omitted: Set<string>) {
  const subset = all ? fields : fields.filter(name => !omitted.has(name))
  return list(subset, 'x')
}
