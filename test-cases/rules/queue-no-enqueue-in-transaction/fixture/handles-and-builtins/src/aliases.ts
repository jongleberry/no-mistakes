import { withTx } from './tx'
declare function expose(value: number[]): void

abstract class Shelf {
  items(): number[] { return [...[1, 2]] }
  run() {
    return withTx(async () => {
      const items = this.items()
      const copy = items
      copy.slice(1)
      const changed = this.items()
      changed.slice = () => []
      changed.slice(1)
      const escaped = this.items()
      expose(escaped)
      escaped.slice(1)
    })
  }
}
class EmptyShelf extends Shelf { items() { return [] } }
class FullShelf extends Shelf {}
new EmptyShelf().run()
new FullShelf().run()
