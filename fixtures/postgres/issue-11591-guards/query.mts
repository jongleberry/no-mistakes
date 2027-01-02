export function dynamic(input: { clause?: string }) {
  const args = [1]
  const pieces = []
  if (input.clause !== undefined) {
    args.push(input.clause)
    pieces.push(input.clause)
  }
  const text = `SELECT 1 ${pieces.join(' ')}`
  return { text, values: args }
}

export function aliased(input: any) {
  const args = [1]
  const pieces = []
  const ref = pieces
  if (input.id !== undefined) {
    args.push(input.id)
    pieces.push(`AND id = $${args.length}`)
  }
  ref.push(input.tail)
  const text = `SELECT 1 WHERE x = $1 ${pieces.join(' ')}`
  return { text, values: args }
}

export function optional(input: any) {
  const args = [1]
  const pieces = []
  if (input.id !== undefined) {
    args.push?.(input.id)
    pieces.push(`AND id = $${args.length}`)
  }
  const text = `SELECT 1 WHERE x = $1 ${pieces.join(' ')}`
  return { text, values: args }
}

export function replaced(input: any) {
  let args = [1]
  const pieces = []
  if (input.id !== undefined) {
    args.push(input.id)
    pieces.push(`AND id = $${args.length}`)
  }
  args = input.args
  const text = `SELECT 1 WHERE x = $1 ${pieces.join(' ')}`
  return { text, values: args }
}

export function shadowed(input: any) {
  const args = [1]
  const pieces = []
  if (input.id !== undefined) {
    const args = input.args
    args.push(input.id)
    pieces.push(`AND id = $${args.length}`)
  }
  const text = `SELECT 1 WHERE x = $1 ${pieces.join(' ')}`
  return { text, values: args }
}

export function escaped(input: any) {
  const args = [1]
  const pieces = []
  if (input.id !== undefined) {
    args.push(input.id)
    pieces.push(`AND id = $${args.length}`)
  }
  input.change(args)
  const text = `SELECT 1 WHERE x = $1 ${pieces.join(' ')}`
  return { text, values: args }
}

export function conditional(input: any) {
  const args = [1]
  const pieces = []
  if (input.id !== undefined) {
    args.push(input.id)
    pieces.push(input.flag ? 'AND active' : input.clause)
  }
  const text = `SELECT 1 WHERE x = $1 ${pieces.join(' ')}`
  return { text, values: args }
}

export function changedPosition(input: any) {
  const args = [1]
  const pieces = []
  if (input.id !== undefined) {
    args.push(input.id)
    pieces.push(`AND id = $${input.length}`)
  }
  const text = `SELECT 1 WHERE x = $1 ${pieces.join(' ')}`
  return { text, values: args }
}

export function mismatched(input: any) {
  const args = [1]
  const pieces = []
  if (input.id !== undefined) {
    args.push(input.other)
    pieces.push(`AND id = $${args.length}`)
  }
  const text = `SELECT 1 WHERE x = $1 ${pieces.join(' ')}`
  return { text, values: args }
}

export function interpolated(input: any) {
  const args = [1]
  const pieces = []
  if (input.id !== undefined) {
    args.push(input.id)
    pieces.push(`AND id = ${args.length}`)
  }
  const text = `SELECT 1 WHERE x = $1 ${pieces.join(' ')}`
  return { text, values: args }
}
