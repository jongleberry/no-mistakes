import { write } from './db.mjs'
import { pages } from './pages.mjs'

function load(execute: typeof write) { return pages(execute) }

export abstract class Reader {
  read(page = load(write)) { return page }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class Plain extends Reader {}
class Cached extends Reader { read(page = Promise.resolve()) { return page } }
new Plain().run([1, 2])
new Cached().run([1, 2])
