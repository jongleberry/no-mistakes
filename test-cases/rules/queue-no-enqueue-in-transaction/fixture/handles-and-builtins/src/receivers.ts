import { withTx } from './tx'

abstract class Batch {
  items() { return [1, 2] }
  run() {
    return withTx(async () => this.items().slice(1))
  }
}
class Empty extends Batch { items() { return [] } }
class Full extends Batch {}
new Empty().run()
new Full().run()
