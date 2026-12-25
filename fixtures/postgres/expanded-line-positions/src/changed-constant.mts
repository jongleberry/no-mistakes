import type { TxQuery } from '@db/client'

const PARTS = {
  order: '\nORDER BY id\n',
}
PARTS.order = dynamicOrder()

declare function dynamicOrder(): string

export function changedConstant(query: TxQuery) {
  return query(`SELECT id FROM rooms ${PARTS.order}
    OFFSET 5`)
}
