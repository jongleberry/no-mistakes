import { withTx } from './tx'
import { enqueue } from '@sample/jobs'

class Parent {
  get job() { return enqueue }
  get pair() { return enqueue }
  set pair(value: typeof enqueue) {}
  local() {}
}

class Sender extends Parent {
  run() {
    return withTx(async () => {
      super['job']('receipt')
      super.job('receipt')
      this.job('receipt')
      super.pair('receipt')
      this.pair('receipt')
      super.local()
      super['local']()
    })
  }
}
new Sender().run()

class Direct {
  get job() { return enqueue }
  run() { return withTx(async () => this.job('receipt')) }
}
new Direct().run()
