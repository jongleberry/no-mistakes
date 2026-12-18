import { query as direct } from '@db/psql'
import type { Nested, Options } from './options'

export async function replace(options: Nested, makeClient: (result: unknown) => Options) {
  options.client = makeClient(await (options.client?.query ?? direct)('SELECT id FROM original OFFSET 1'))
  const after = options.client?.query ?? direct
  after('SELECT id FROM replacement OFFSET 1')
}
