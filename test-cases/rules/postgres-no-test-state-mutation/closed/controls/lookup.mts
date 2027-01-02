const plans = Object.freeze({
  a: 'SELECT 1', b: 'SELECT 2', c: 'SELECT 3', d: 'SELECT 4',
  e: 'SELECT 5', f: 'SELECT 6', g: 'SELECT 7', h: 'SELECT 8',
  i: 'SELECT 9', j: 'SELECT 10', k: 'SELECT 11', l: 'SELECT 12',
  m: 'SELECT 13', n: 'SELECT 14', o: 'SELECT 15', p: 'SELECT 16',
  q: 'TRUNCATE trees',
})

export function plan(key: string) {
  if (typeof key !== 'string') throw new TypeError()
  if (!Object.hasOwn(plans, key)) throw new Error()
  return plans[key as keyof typeof plans]
}

export function fallback(key: string) {
  if (typeof key !== 'string') throw new TypeError()
  if (!Object.hasOwn(plans, key)) return null
  return plans[key as keyof typeof plans]
}
