declare function write(): number

abstract class Batches {
  get rows() { for (const id of [1, 2]) write(); return [] }
  set entries(ids: number[]) { for (const id of ids) write() }
  run(ids: number[]) { for (const id of ids) write() }
  skip(ids: number[]) { for (const id of ids) write() }
}
class Forward extends Batches {
  get rows() { return super.rows }
  set entries(ids: number[]) { super.entries = ids }
  run(ids: number[]) { super['run'](ids) }
  skip(ids: number[]) {}
}
const batches = new Forward()
batches.rows
batches.entries = [1, 2]
batches.run([1, 2])
