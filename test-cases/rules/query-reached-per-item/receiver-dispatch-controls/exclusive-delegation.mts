declare function write(): number;

abstract class Parent {
  read() { return 0 }
  run(ids: number[]) { ids.forEach(() => this.read()) }
}
class Forward extends Parent {
  read() { return write() }
  run(ids: number[]) { super.run(ids) }
}
new Forward().run([1, 2])

abstract class Other {
  static run() {}
  read() { return 0 }
  run(ids: number[]) { ids.forEach(() => this.read()) }
}
class Single extends Other {
  static inspect() { super.run() }
  read() { return write() }
  run(ids: number[]) { this.read() }
}
Single.inspect()
new Single().run([1, 2])
