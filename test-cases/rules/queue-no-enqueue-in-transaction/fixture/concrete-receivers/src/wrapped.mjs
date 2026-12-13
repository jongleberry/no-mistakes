import { withTx } from './tx'

class Parent {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
export default (class extends Parent {
  send() {}
  start() { return withTx(async () => this.send()) }
})
