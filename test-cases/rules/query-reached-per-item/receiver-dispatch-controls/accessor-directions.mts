declare function write(): number
abstract class Source {
  get rows() { for (const id of [1, 2]) write(); return 1 }
  set entries(value: number) { for (const id of [1, 2]) write() }
  get records() { for (const id of [1, 2]) write(); return 1 }
  set next(value: number) { for (const id of [1, 2]) write() }
}
class Forward extends Source {
  get rows() { super['rows'] = 1; return 1 }
  set entries(value: number) { void super['entries'] }
  get records() { return super['records'] }
  set next(value: number) { super['next'] = value }
}
const target = new Forward()
target.rows
target.entries = 1
target.records
target.next = 1
