import { read } from '@app/db'

interface Queue {
  length: string
  push(name: string): string
}

export async function byText(name: string) {
  return await read(`SELECT id FROM widgets WHERE name = $${name}`)
}

export async function byCallerNumber(position: number, name: string) {
  return await read(`SELECT id FROM widgets WHERE name = $${position}`, [name])
}

export async function byCounter(name: string) {
  let position = 0
  return await read(`SELECT id FROM widgets WHERE name = $${++position}`, [name])
}

export async function byQueue(queue: Queue, name: string) {
  return await read(`SELECT id FROM widgets WHERE name = $${queue.push(name)}`, [name])
}

export async function byQueueLength(queue: Queue, name: string) {
  return await read(`SELECT id FROM widgets WHERE name = $${queue.length}`, [name])
}

export async function byUntyped({ values }: { values: unknown[] }, name: string) {
  return await read(`SELECT id FROM widgets WHERE name = $${values.push(name)}`, values)
}

export async function byNested(cursor: { values: unknown[] }) {
  return await read(`SELECT id FROM widgets WHERE name = $${cursor.values.length}`, cursor.values)
}

export async function byOptional(name: string, values?: unknown[]) {
  return await read(`SELECT id FROM widgets WHERE name = $${values?.length}`, [name])
}

export async function byProduct(values: unknown[]) {
  return await read(`SELECT id FROM widgets WHERE name = $${values.length * 2}`, values)
}

export async function byFraction(values: unknown[]) {
  return await read(`SELECT id FROM widgets WHERE name = $${values.length + 0.5}`, values)
}

export async function withSuffix(values: unknown[], suffix: string) {
  return await read(`SELECT id FROM widgets WHERE name = $${values.length}${suffix}`, values)
}

export async function withDigit(values: unknown[]) {
  return await read(`SELECT id FROM widgets WHERE name = $${values.length}0`, values)
}

export async function insideName(shards: unknown[]) {
  return await read(`SELECT id FROM widgets_$${shards.length}`)
}

export async function insideText(values: unknown[]) {
  return await read(`SELECT id FROM widgets WHERE name = '$${values.length}'`)
}
