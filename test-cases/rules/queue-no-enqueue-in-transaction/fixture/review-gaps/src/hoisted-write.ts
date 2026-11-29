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
