import { withTx } from './tx'

abstract class Parent {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
export default abstract class extends Parent {
  send() {}
  start() { return withTx(async () => this.send()) }
}
