import { withTx } from './tx'

class Base {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
class Middle extends Base { start() { return super.run() } }
export class Leaf extends Middle { async run() {} }

class Hidden {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
class Delegate extends Hidden { start() { return super.run() } }
export class ReplacesBoth extends Delegate {
  async run() {}
  async start() {}
}

class Origin {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
class First extends Origin { start() { return super['run']() } }
class Second extends First {
  async run() {}
  next() { return super.start() }
}
export class Final extends Second { async start() {} }

class Paired {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
class TwoEntries extends Paired {
  start() { return super.run() }
  other() { return super.run() }
}
export class KeepsOne extends TwoEntries {
  async run() {}
  async start() {}
}
