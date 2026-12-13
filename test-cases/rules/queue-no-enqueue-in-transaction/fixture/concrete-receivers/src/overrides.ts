import { withTx } from './tx'

class Replaced {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
new Replaced().run()
export class Replacement extends Replaced {
  async run() {}
}

class Delegated {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
export class Delegate extends Delegated {
  run() { return super.run() }
}

class Mixed {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
export class Hides extends Mixed { async run() {} }
export class Keeps extends Mixed {}

class Ancestor {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
class Middle extends Ancestor { async run() {} }
export class Leaf extends Middle {}

class LastBase {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
class Bridge extends LastBase {}
export default class extends Bridge { async run() {} }

class OtherEntry {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
export class ViaAnotherMethod extends OtherEntry {
  async run() {}
  start() { return super.run() }
}

export class Direct {
  publish() {}
  run() { return withTx(async () => this.publish()) }
}
export class HidesDirect extends Direct { async run() {} }
