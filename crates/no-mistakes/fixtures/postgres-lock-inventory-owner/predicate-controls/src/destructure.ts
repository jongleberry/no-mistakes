import { write } from "@example/db"

export function search(codes: string[], labels: string[]) {
  if (!(codes.length || labels.length)) return []
  const terms: string[] = []
  const values: unknown[] = []
  const [item] = codes.splice(0)
  if (codes.length) terms.push("active")
  if (labels.length) terms.push("published")
  return write(`SELECT id FROM lanterns WHERE ${terms.join(" OR ")} FOR SHARE`, values)
}
