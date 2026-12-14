class Base { static run() { setTimeout(() => {}, 5) } }
export function boot() {
  const Alias = Base
  class Child extends Alias { static start() { return super.run() } }
  return Child.start()
}
