import { read } from '@app/db'

const NAMES = ['id', 'label'] as const

// Another module may change an exported list, so what it holds is not known.
export const EXPORTED = ['id', 'label', 'created_at']

function joined(names: readonly string[]): string {
  return names.join(', ')
}

// A local constant hides the module's list of the same name.
function localList(): string {
  const NAMES = EXPORTED
  return NAMES.join(', ')
}

function localListPassedOn(): string {
  const NAMES = EXPORTED
  return joined(NAMES)
}

function moduleList(): string {
  return joined(NAMES)
}

export async function readsLocalList() {
  return await read(`SELECT ${localList()} FROM widgets w FOR UPDATE`)
}

export async function readsLocalListPassedOn() {
  return await read(`SELECT ${localListPassedOn()} FROM widgets w FOR UPDATE`)
}

// This list is the module's, so the lock is found.
export async function readsModuleList() {
  return await read(`SELECT ${moduleList()} FROM widgets w FOR UPDATE`)
}
