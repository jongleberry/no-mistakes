import { withTx } from './tx'

export class Sender {
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
