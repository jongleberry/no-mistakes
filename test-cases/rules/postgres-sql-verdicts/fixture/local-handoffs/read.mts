import { query, openSession } from '@example/db'

function list(run) {
  return run('SELECT id FROM books OFFSET 1')
}
list(query)
list(query)

function read(text) {
  return query(text)
}
read('SELECT id FROM books OFFSET 2')

function fromRecord(options) {
  return query(options.text)
}
fromRecord({ text: 'SELECT id FROM books OFFSET 3' })

function pass(text) {
  return text
}
query(pass('SELECT id FROM books OFFSET 4'))

async function session(task) {
  const run = await openSession()
  return task(run)
}
session(run => run('SELECT id FROM books OFFSET 5'))
