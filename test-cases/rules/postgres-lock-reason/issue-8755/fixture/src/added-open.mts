import { read } from '@app/db'

const SIZE = 10
const EXTRA = 5

// Two numbers are added up: this prints 15, not 105.
export async function numbers(all: boolean) {
  return await read(`SELECT id FROM widgets LIMIT ${all ? SIZE + EXTRA : SIZE}`)
}

export async function unknownText(condition: string, mine: boolean) {
  const where = mine ? 'WHERE ' + condition : ''
  return await read(`SELECT id FROM widgets ${where}`)
}

export async function otherOperator(mine: boolean) {
  return await read(`SELECT id FROM widgets LIMIT ${mine ? SIZE * EXTRA : SIZE}`)
}

// Without a test of its length, the list can be empty.
export async function canBeEmpty(name?: string) {
  const filters: string[] = []
  if (name) filters.push('name = $1')
  const where = 'WHERE ' + filters.join(' AND ')
  return await read(`SELECT id FROM widgets ${where}`, [name])
}
