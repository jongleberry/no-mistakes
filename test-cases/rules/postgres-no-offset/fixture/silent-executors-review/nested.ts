import { query as direct } from '@db/psql'
import type { Nested, Options } from './options'

export function nested(options: Nested, custom: Options) {
  const before = options.client?.query ?? direct
  options.client = custom
  const after = options.client?.query ?? direct
  before('SELECT id FROM before_parent OFFSET 1')
  after('SELECT id FROM after_parent OFFSET 1')
}
