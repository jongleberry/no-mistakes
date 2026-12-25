// The helpers are outside `include`: left out on purpose, so no advisory.
import { beginTransaction } from '@app/db'
import {
  buildOutside,
  lockOutside,
  lockOutsideUntyped,
  touchOutside,
  truncatedOutside,
} from '../outside/helpers.mts'

export async function readable(id: string) {
  await using query = await beginTransaction()
  await touchOutside(id, query)
}

export async function unreadable(input: string) {
  await using query = await beginTransaction()
  await buildOutside(input, query)
}

export async function cutOff(flags: boolean[]) {
  await using query = await beginTransaction()
  await truncatedOutside(flags, query)
}

export async function locked(id: string) {
  await using query = await beginTransaction()
  await lockOutside(id, query)
}

export async function lockedUntyped(id: string) {
  await using query = await beginTransaction()
  await lockOutsideUntyped(id, query)
}
