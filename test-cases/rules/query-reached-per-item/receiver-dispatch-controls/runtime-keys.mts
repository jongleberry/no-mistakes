declare function write(value: unknown): void
function store(extra: Record<string, number>) {
  const rows: Record<'seed', number> = { seed: 0, ...extra }
  ;(Object.keys(rows)).forEach(key => write(key))
  ;(Object.values(rows)).map(value => write(value))
  ;((Object.entries(rows))).forEach(pair => write(pair))
  Object.keys(rows).forEach(key => write(key))
  for (const key in rows) write(key)
  const fixed: Record<'seed', number> = { seed: 0 }
  Object.keys(fixed).forEach(key => write(key))
}
