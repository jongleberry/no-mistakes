import { withTx } from './tx'

export class Batch {
  items(): { push(job: string): unknown } { return ['first'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
class Local extends Batch { items() { return ['local'] } }
new Local().run()

class Parent {
  protected items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
class Child extends Parent {}
class Leaf extends Child {}
export { Leaf as External }

class Renamed {
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
const Alias = Renamed
export { Alias }

export default class Sender {
  protected constructor() {}
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
