import { beginTransaction as start, beginReplicaTransaction as replica } from '@db/psql'

export function beginTransaction() { return start() }
export function beginReplicaTransaction() { return replica() }
