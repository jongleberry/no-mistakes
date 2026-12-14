class Base { run() { setTimeout(() => {}, 4) } }
export function boot() {
  const First = Base
  const Second = First
  class Child extends Second { constructor() { super(); super.run() } }
  return new Child()
}
