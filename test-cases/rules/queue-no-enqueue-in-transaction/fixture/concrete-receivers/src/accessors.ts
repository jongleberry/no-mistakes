import { withTx } from './tx'

class Getter {
  publish() {}
  get job() { return withTx(async () => this.publish()) }
}
export class Reads extends Getter { get job() { return super.job } }

class Hidden {
  publish() {}
  get job() { return withTx(async () => this.publish()) }
}
export class Replaces extends Hidden { get job() { return Promise.resolve() } }

class Setter {
  publish() {}
  set job(value: string) { void withTx(async () => this.publish()) }
}
export class Writes extends Setter { set job(value: string) { super.job = value } }

class Bracket {
  publish() {}
  get job() { return withTx(async () => this.publish()) }
}
class Middle extends Bracket { get start() { return super['job'] } }
export class Leaf extends Middle { get job() { return Promise.resolve() } }

class ReplacedSetter {
  publish() {}
  set job(value: string) { void withTx(async () => this.publish()) }
}
export class Ignores extends ReplacedSetter { set job(value: string) {} }

class PairedBase {
  publish() {}
  get job() { return withTx(async () => this.publish()) }
}
class ReadBase extends PairedBase { get start() { return super.job } }
export class ReplacesPair extends ReadBase {
  get job() { return Promise.resolve() }
  get start() { return Promise.resolve() }
  set start(value: Promise<void>) {}
}

class PairOrigin {
  publish() {}
  get job() { return withTx(async () => this.publish()) }
}
export class DelegatingPair extends PairOrigin {
  get job() { return super.job }
  set job(value: Promise<void>) {}
}
