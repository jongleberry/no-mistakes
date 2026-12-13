import { withTx } from './tx'

class Local {
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
new Local().run()

export class Closed {
  private constructor() {}
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}

export class Fixed {
  private items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}

class Separate { items() { return ["local"] } }
export class Inherited extends Separate {
  fixed() { return withTx(async () => super.items().push('receipt')) }
}

class TypeOnly {
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
export type { TypeOnly }

class FactoryBase {
  items() { return ['local'] }
  run() { return withTx(async () => this.items().push('receipt')) }
}
export class FactoryOnly extends FactoryBase {
  private constructor() { super() }
}
