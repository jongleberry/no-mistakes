import { read } from '@example/db'
import { page as text, choose, byKeys, before } from './parts.mjs'

export function search(filter: { id: number } | { title: string }, rows: { key: number }[], more: boolean) {
  read(text)
  read(before(new Date(0)))
  read(choose(filter))
  read(byKeys(rows, more))
}
