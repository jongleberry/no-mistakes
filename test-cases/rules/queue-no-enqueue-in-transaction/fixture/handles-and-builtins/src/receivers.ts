import { withTx } from './tx'

abstract class Batch {
  items() { return [...[1, 2]] }
  run() {
    return withTx(async () => this.items().slice(1))
  }
}
class Empty extends Batch { items() { return [] } }
class Full extends Batch {}
new Empty().run()
new Full().run()

import { queue } from '@sample/jobs'
abstract class Sender {
  sink(): { add(job: string): unknown } { return new Set<string>() }
  run() {
    return withTx(async () => this.sink().add('receipt'))
  }
}
class Local extends Sender {}
class Remote extends Sender { sink() { return queue } }
new Local().run()
new Remote().run()

import { enqueue } from '@sample/jobs'
abstract class Group {
  items() { return [...[{ add: enqueue }]] }
  run() {
    return withTx(async () => this.items()[0].add('receipt'))
  }
}
class GroupA extends Group {}
class GroupB extends Group { items() { return [...[{ add: enqueue }]] } }
new GroupA().run()
new GroupB().run()
