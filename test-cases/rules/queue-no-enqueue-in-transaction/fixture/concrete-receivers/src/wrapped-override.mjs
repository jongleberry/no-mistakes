import { withTx } from './tx'

class Internal {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
export default (class Replacement extends Internal {
  async run() {}
})
