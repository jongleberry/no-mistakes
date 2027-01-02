import { query } from 'db'
import { plan as choose, fallback } from './lookup.mts'
import { absent } from './missing.mts'

export function run(key: string, other: (s: string) => string, flag: boolean) {
  query(choose(key))
  query(choose('a'))
  query(choose('absent'))
  query(fallback(key))
  query(absent(key))
  query(choose?.(key))
  query(flag ? choose(key) : other(key))
  let alias = choose
  alias = other
  query(alias(key))
  function shadow(choose: (s: string) => string) {
    query(choose(key))
  }
  shadow(other)
  query('DROP TABLE trees')
}

export function coercion() {
  query(choose({ toString() { return 'a' } } as unknown as string))
}
