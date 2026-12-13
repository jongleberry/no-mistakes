export class Base {
  constructor() { this.job() }
  get job() { setTimeout(() => {}, 1); return () => {} }
}
class Child extends Base {
  job() { setTimeout(() => {}, 2) }
}

class Parent {
  get pair() { setTimeout(() => {}, 3); return () => {} }
  set pair(value) { setTimeout(() => {}, 4) }
  set writeOnly(value) { setTimeout(() => {}, 5) }
}
class Direct extends Parent {
  constructor() {
    super()
    super['pair']()
    this.pair()
    this.writeOnly()
  }
}

class Plain {
  constructor() { this.send() }
  get send() { setTimeout(() => {}, 6); return () => {} }
}

class Hidden {
  get task() { setTimeout(() => {}, 7); return () => {} }
}
class Shadow extends Hidden {
  task = () => {}
  constructor() { super(); this.task() }
}
class InheritedField extends Shadow {
  run() { this.task() }
  constructor() { super(); this.run() }
}
class Early {
  constructor() { this.task() }
  get task() { setTimeout(() => {}, 8); return () => {} }
}
class EarlyChild extends Early {
  task = () => {}
}
class ExplicitBase {
  get task() { setTimeout(() => {}, 9); return () => {} }
}
class Explicit extends ExplicitBase {
  ['task'] = function () {}
  constructor() { super(); this.task(); super.task() }
}

class Outer {
  task = () => {}
  static check() { setTimeout(() => {}, 13) }
  get value() { setTimeout(() => {}, 14); return () => {} }
}

export function boot() {
  function Outer() {}
  class Local extends Outer {
    constructor() { super(); this.task(); super.value() }
    task() { setTimeout(() => {}, 15) }
  }
  new Local()
  Local.check()
  {
    class Mixed extends Base {
      job() {}
      static job() { setTimeout(() => {}, 16) }
    }
    class StaticOnly extends Base {
      static get job() { setTimeout(() => {}, 17); return () => {} }
    }
  }
  {
    class Mixed extends Base {}
    class StaticOnly extends Base {}
    new Mixed()
    new StaticOnly()
  }
  new Base()
  new Child()
  new Direct()
  new Plain()
  new Shadow()
  new EarlyChild()
  new Explicit()
  new InheritedField()
  {
    class Twin extends Base { get job() { setTimeout(() => {}, 11); return () => {} } }
  }
  {
    class Twin extends Base { job() { setTimeout(() => {}, 12) } }
    new Twin()
  }
}
