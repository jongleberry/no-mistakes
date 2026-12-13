declare function write(): number
abstract class Counter {
  set count(value: number) { for (const id of [1, 2]) write() }
  set level(value: number) { for (const id of [1, 2]) write() }
  set total(value: number) { for (const id of [1, 2]) write() }
}
class Increment extends Counter {
  set count(value: number) { super.count++ }
  set level(value: number) { --super['level'] }
  set total(value: number) { super.total += value }
}
const counter = new Increment()
counter.count = 2
counter.level = 1
counter.total = 3
