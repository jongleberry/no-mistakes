declare function write(): number;

abstract class Initial {
  constructor(ids: number[]) { for (const id of ids) this.read() }
  read() { return 0 }
}
class Created extends Initial {
  constructor(ids: number[]) { super(ids) }
  read() { return write() }
}
new Created([1, 2])

abstract class Replaced {
  read() { return write() }
  run(ids: number[]) { for (const id of ids) this.read() }
}
class Single extends Replaced {
  read() { return 0 }
  run(ids: number[]) { this.read() }
}
new Single().run([1, 2])

abstract class Nested {
  read() { return 0 }
  run(ids: number[]) { for (const id of ids) this.read() }
}
class Wrapped extends Nested {
  static run() {}
  read() { return write() }
  run(ids: number[]) {
    const forward = () => super.run(ids)
    forward()
  }
}
new Wrapped().run([1, 2])

abstract class Skipped {
  static run() {}
  read() { return write() }
  run(ids: number[]) { ids.forEach(() => this.read()) }
}
class Local extends Skipped {
  run(ids: number[]) { this.read() }
  static run() {
    const invoke = () => super.run()
    invoke()
  }
}
Local.run()
new Local().run([1, 2])
