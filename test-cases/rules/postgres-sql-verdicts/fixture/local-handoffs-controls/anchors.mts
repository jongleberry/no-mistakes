import { query, openSession } from '@example/db'
function read(text) {
  return query(text)
}
// lock-reason: prevents: double charge; writer: billing
query('SELECT * FROM orders FOR UPDATE')
read('SELECT id FROM books\nWHERE id > 2\nFOR UPDATE')

function log(run) {
  run.query('SELECT id FROM books OFFSET 1')
}
const tx = await openSession()
tx.query = console.log
log(tx)
