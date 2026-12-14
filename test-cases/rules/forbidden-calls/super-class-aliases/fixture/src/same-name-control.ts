class Base { run() { setTimeout(() => {}, 2) } }
const Original = Base
export function boot() {
  const Base = Original
  class Child extends Base { constructor() { super() } }
  return new Child()
}
