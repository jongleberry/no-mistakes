import { withTx } from './tx'

class Root {
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
const Base = Root
export class Descendant extends Base {}

export const Expression = class {
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}

export default class {
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
