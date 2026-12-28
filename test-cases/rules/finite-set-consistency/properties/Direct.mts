export type IndexAlias = {
  state: 'new' | 'ready'
  [key: string]: string
}
export interface IndexInterface {
  state: 'new' | 'ready'
  [key: string]: string
}
export type SymbolAlias = {
  state: 'new' | 'ready'
  [Symbol.iterator](): Iterator<string>
}
export interface SymbolInterface {
  state: 'new' | 'ready'
  [Symbol.iterator](): Iterator<string>
}
export interface SuppressedInterface {
  // no-mistakes-disable-next-line finite-set-consistency
  state?: 'new' | 'ready'
}
