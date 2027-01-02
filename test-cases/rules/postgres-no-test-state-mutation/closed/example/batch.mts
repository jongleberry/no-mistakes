import { query } from 'db'

export function batch(items: number[]) {
  const parts: string[] = []
  const args: number[] = []
  for (const id of items) {
    args.push(id)
    const slot = args.length
    parts.push(`($${slot}::int)`)
  }
  const head = `WITH ids(n) AS (VALUES ${parts.join(', ')})`
  query(`/* batch */ ${head} SELECT n FROM ids`, args)
}
