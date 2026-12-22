export function build() {
  return { text: 'SELECT id FROM posts', values: [] }
}

export function buildConditional(flag: boolean) {
  if (flag) {
    return { text: 'SELECT id FROM posts', values: [] }
  }
  return { text: 'SELECT id FROM comments', values: [] }
}

export function buildDynamic(table: string) {
  return { text: `SELECT id FROM ${table}`, values: [] }
}

export function buildOpenSpread(extra: Record<string, unknown>) {
  return { text: 'SELECT id FROM posts', ...extra, values: [] }
}

export function buildPlainString() {
  return 'SELECT id FROM posts'
}
