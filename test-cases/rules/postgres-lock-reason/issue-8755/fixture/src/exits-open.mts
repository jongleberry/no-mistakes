import { read } from '@app/db'

export async function leftTheLoopFirst(names: string[], stop: boolean) {
  let text = 'SELECT id FROM widgets'
  for (const name of names) {
    if (name) {
      text += ' FOR UPDATE'
      if (stop) break
      return []
    }
  }
  return await read(text)
}

export async function leftTheSwitchFirst(kind: string, stop: boolean) {
  let text = 'SELECT id FROM widgets'
  switch (kind) {
    case 'locked':
      if (stop) {
        text += ' FOR UPDATE'
        if (text) break
        return []
      }
      break
    default:
      break
  }
  return await read(text)
}

export async function changedByCallback(names: string[]) {
  let text = 'SELECT id FROM widgets'
  names.forEach(name => {
    if (name) {
      text += ' FOR UPDATE'
      return
    }
    text += ''
  })
  return await read(text)
}

export async function returnedInTry(name?: string) {
  let text = 'SELECT id FROM widgets'
  try {
    if (!name) return []
    text += ' WHERE name = $1'
    await read('SELECT 1')
  } catch {
    text += ' FOR UPDATE'
  }
  return await read(text, [name])
}

function check(value: boolean) {
  if (!value) throw new Error('nothing to filter')
}

export async function checkedByHelper(name?: string) {
  const filters: string[] = []
  if (name) filters.push('name = $1')
  check(filters.length > 0)
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [name])
}

export async function comparedWithOtherNumber(name?: string) {
  const filters: string[] = []
  if (name) filters.push('name = $1')
  if (filters.length < 2) {
    return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [name])
  }
  return []
}

export async function eitherTest(name: string | undefined, all: boolean) {
  const filters: string[] = []
  if (name) filters.push('name = $1')
  if (filters.length === 0 && !all) return []
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [name])
}
