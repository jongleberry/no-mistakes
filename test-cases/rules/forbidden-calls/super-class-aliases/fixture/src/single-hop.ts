class Base { run() { setTimeout(() => {}, 3) } }
export function boot() {
  const Alias = Base
  class Child extends Alias { constructor() { super(); super.run() } }
  return new Child()
}
