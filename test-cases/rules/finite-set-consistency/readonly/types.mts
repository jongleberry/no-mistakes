export type State = 'new' | 'done'
type Ticket = { state: 'new' | 'ready' }
export type Mutable = { tickets: Ticket[] }
export type Board = { tickets: readonly Ticket[] }
export type List = { tickets: ReadonlyArray<Ticket> }

export type Direct = {
  // no-mistakes-disable-next-line finite-set-consistency
  state?: 'new'
}
export type Nested = {
  ticket: {
    // no-mistakes-disable-next-line finite-set-consistency
    state?: 'new'
  }
}
export type Combined = {
  // no-mistakes-disable-next-line finite-set-consistency
  state: 'new'
} & {
  state: 'ready'
}
export type Choice = {
  kind: 'issue'
  state?: 'new'
} | { kind: 'note' }
export type Duplicate = {
  ticket: {
    state: 'new'
    state: 'done'
  }
}
export type Tuple = readonly [Ticket]
export type Malformed = ReadonlyArray<Ticket, Ticket>
