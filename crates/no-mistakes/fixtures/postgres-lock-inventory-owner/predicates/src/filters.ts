import { write } from "@example/db"
export async function search(codes: string[], labels: string[]) {
  if (!(codes.length || labels.length)) return []
  const filters: string[] = []
  const values: unknown[] = []
  if (codes.length) filters.push(`id = ANY($${values.push(codes)}::uuid[])`)
  if (labels.length) filters.push(`name = ANY($${values.push(labels)}::text[])`)
  return write(`SELECT id FROM lanterns WHERE ${filters.join(' OR ')}`, values)
}

export async function unguarded(codes: string[], labels: string[]) {
  const filters: string[] = []
  const values: unknown[] = []
  if (codes.length) filters.push(`id = ANY($${values.push(codes)}::uuid[])`)
  if (labels.length) filters.push(`name = ANY($${values.push(labels)}::text[])`)
  return write(`SELECT id FROM lanterns WHERE ${filters.join(' OR ')}`, values)
}

export async function partial(codes: string[], labels: string[]) {
  if (!codes.length) return []
  const filters: string[] = []
  const values: unknown[] = []
  if (codes.length) filters.push(`id = ANY($${values.push(codes)}::uuid[])`)
  if (labels.length) filters.push(`name = ANY($${values.push(labels)}::text[])`)
  return write(`SELECT id FROM lanterns WHERE ${filters.join(' OR ')}`, values)
}

export async function mutated(codes: string[], labels: string[]) {
  if (!(codes.length || labels.length)) return []
  codes.length = 0
  const filters: string[] = []
  const values: unknown[] = []
  if (codes.length) filters.push(`id = ANY($${values.push(codes)}::uuid[])`)
  if (labels.length) filters.push(`name = ANY($${values.push(labels)}::text[])`)
  return write(`SELECT id FROM lanterns WHERE ${filters.join(' OR ')}`, values)
}

export async function rebound(codes: string[], labels: string[]) {
  if (!(codes.length || labels.length)) return []
  labels = []
  const filters: string[] = []
  const values: unknown[] = []
  if (codes.length) filters.push(`id = ANY($${values.push(codes)}::uuid[])`)
  if (labels.length) filters.push(`name = ANY($${values.push(labels)}::text[])`)
  return write(`SELECT id FROM lanterns WHERE ${filters.join(' OR ')}`, values)
}
