class Base {}

export function bootConstructed() {
  return new (class extends Base {
    timer = setTimeout(() => {}, 7)
  })()
}

export function bootCreatedOnly() {
  return class extends Base {
    timer = setTimeout(() => {}, 8)
  }
}

export function bootCtor() {
  return new (class extends Base {
    constructor() {
      super()
      setTimeout(() => {}, 9)
    }
  })()
}
