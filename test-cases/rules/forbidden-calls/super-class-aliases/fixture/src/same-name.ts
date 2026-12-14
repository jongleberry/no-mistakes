class Base { run() { setTimeout(() => {}, 1) } }
const Original = Base
export function boot() {
  const Base = Original
  class Child extends Base { constructor() { super(); super.run() } }
  return new Child()
}
