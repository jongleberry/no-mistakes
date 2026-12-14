class Base { run() { setTimeout(() => {}, 6) } }
export function boot() {
  function Base() {}
  class Child extends Base { constructor() { super(); super.run() } }
  return new Child()
}
