import { write } from "@example/db"

export function search(codes: string[], labels: string[], enabled: boolean) {
  if (!(codes.length || labels.length)) return []
  const terms: string[] = []
  const values: unknown[] = []
  if (codes.length) { if (enabled) terms.push("active") }
  if (labels.length) terms.push("published")
  return write(`SELECT id FROM lanterns WHERE ${terms.join(" OR ")} FOR SHARE`, values)
}
