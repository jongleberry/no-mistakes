import { withTx } from './tx'
import { enqueue } from '@sample/jobs'

export function publish(rows: { id: string }[]) {
  function selectPublisher() {
    work = (row) => enqueue({ id: row.id })
  }
  let work = (_row: { id: string }) => 0
  selectPublisher()
  return withTx(async () => rows.map(work))
}

export function publishFromOptionalCallback() {
  function selectPublisher() {
    callback = (_key, value) => enqueue({ id: String(value) })
  }
  let callback = (_key: string, value: string) => value as unknown
  selectPublisher()
  return withTx(async () => {
    JSON.stringify({ id: 'ready' }, callback)
    'ready'.replace('ready', callback)
  })
}
