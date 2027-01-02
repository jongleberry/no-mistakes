import type { PoolClient } from 'pg'
import { Missing } from './unavailable'

declare class Source {
  connect(): PoolClient
}
interface First extends Disposable, Source {}
interface Last extends Source, Missing {}
declare class Inherited extends Source implements Missing {}
declare class Uncertain extends Missing implements Source {}
class Override extends Source {
  connect = () => undefined as any
}

export function inspect(
  first: First,
  last: Last,
  inherited: Inherited,
  uncertain: Uncertain,
  mixed: Source & Missing,
  override: Override,
  overload: Source & { connect(): Missing },
) {
  first.connect().query('TRUNCATE first_base')
  last.connect().query('TRUNCATE last_base')
  inherited.connect().query('TRUNCATE inherited_method')
  uncertain.connect().query('TRUNCATE missing_superclass')
  mixed.connect().query('TRUNCATE possible_overload')
  override.connect().query('TRUNCATE overridden_method')
  overload.connect().query('TRUNCATE unknown_return')
}
