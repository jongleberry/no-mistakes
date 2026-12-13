import { withTx } from './tx'

export abstract class Batch {
  items(): { push(job: string): unknown } { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}
class Local extends Batch { items() { return ['local'] } }
new Local().run()

abstract class Group {
  items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}
class Small extends Group { items() { return ['small'] } }
class Large extends Group {}
new Small().run()
new Large().run()

abstract class Sender {
  items(): { push(job: string): unknown } { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}
export class PublicSender extends Sender {}
new PublicSender().run()
