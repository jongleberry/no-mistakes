export abstract class Internal {
  private helper() { return 1 }
  run() { return this.helper() }
}

export abstract class Extensible {
  protected helper() { return 2 }
  private invoke() { return this.helper() }
  run() { return this.invoke() }
}

abstract class Aliased {
  private 'helper'() { return 3 }
  private static helper() { return 4 }
  static start() { return this.helper() }
  run() {
    const nested = () => this.helper()
    return nested()
  }
}
export { Aliased as External }

export abstract class Bracket {
  private helper() { return 5 }
  run() { return this['helper']() }
}

export abstract class Native {
  #helper() { return 6 }
  run() { return this.#helper() }
}

export abstract class Public {
  helper() { return 7 }
  run() { return this.helper() }
}

export abstract class Optional {
  private helper() { return 8 }
  run() { return this.helper?.() }
}

export abstract class Computed {
  private ['helper']() { return 9 }
  run() { return this.helper() }
}

class Parent {
  helper() { return 10 }
}
export abstract class Child extends Parent {
  run() { return super.helper() }
}
