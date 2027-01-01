import { openLane, make } from './factory'
const q = openLane('paper')
export const send = make({ queue: q, name: 'fold' })
