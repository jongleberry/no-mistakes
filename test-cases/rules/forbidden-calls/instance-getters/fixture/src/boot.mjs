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

export function boot() {
  new Base()
  new Child()
  new Direct()
  new Plain()
}
