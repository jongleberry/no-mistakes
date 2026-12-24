import { read } from '@app/db'
import { aliased } from '../src/columns.mts'

// The column list lives outside this project and is still read.
export async function list() {
  return await read(`SELECT ${aliased('w')} FROM widgets w`)
}

export async function claim() {
  return await read(`SELECT ${aliased('w')} FROM widgets w FOR UPDATE`)
}
