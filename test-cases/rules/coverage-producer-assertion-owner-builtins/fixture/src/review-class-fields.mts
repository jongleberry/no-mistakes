import { owner } from './owner.mjs'

function opaque(): number[] {
  return []
}

export class StableRows {
  stable: number[] = []

  stableRun() {
    return this.stable.map(() => owner())
  }
}

export class OpaqueRows {
  opaque: number[] = opaque()

  opaqueRun() {
    return this.opaque.map(() => owner())
  }
}

export class CallbackRows {
  rows: number[] = []

  run() {
    return this.rows.map(owner)
  }
}
