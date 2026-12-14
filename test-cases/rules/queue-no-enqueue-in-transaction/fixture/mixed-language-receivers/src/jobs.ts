import { withTx } from './tx'

export abstract class Outbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class TsOnlyOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

abstract class HiddenAliasOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}
export { HiddenAliasOutbox as AliasedOutbox }

export abstract class ProtectedOutbox {
  protected items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class NativeOutbox {
  #items() { return ['first'] }
  run() {
    return withTx(async () => this.#items().push('receipt'))
  }
}

export abstract class CjsOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class MidBaseOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class SuperDelegateOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class BlockedRunOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class CleanJsOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class OpenJsOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class GetterJsOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class FieldJsOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class AnonJsOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class BarrelOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class NsOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class BlockedFieldRunOutbox {
  private items() { return ['first'] }
  run() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class DelegatedGetterOutbox {
  private items() { return ['first'] }
  get value() {
    return withTx(async () => this.items().push('receipt'))
  }
}

export abstract class DirectCtorFieldOutbox {
  private items() { return ['first'] }
  constructor() {
    this.items()
  }
}

export abstract class DirectCtorMethodOutbox {
  private items() { return ['first'] }
  constructor() {
    this.items()
  }
}

export abstract class PairedReadDelegateOutbox {
  private items() { return ['first'] }
  get value() { return 1 }
  set value(_v: number) {
    void withTx(async () => this.items().push('receipt'))
  }
}

export abstract class PairedWriteDelegateOutbox {
  private items() { return ['first'] }
  get value() {
    return withTx(async () => this.items().push('receipt'))
  }
  set value(_v: unknown) {}
}

export abstract class PairedWriteHitOutbox {
  private items() { return ['first'] }
  get value() { return 1 }
  set value(_v: number) {
    void withTx(async () => this.items().push('receipt'))
  }
}
