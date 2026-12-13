declare function write(): number;
abstract class Local {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class Cached extends Local { read() { return 0 } }
new Cached().run([1, 2])

export abstract class PublicBase {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class LocalCache extends PublicBase { read() { return 0 } }
new LocalCache().run([1, 2])

abstract class Shared {
  read() { return write() }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class First extends Shared { read() { return 0 } }
class Second extends Shared {}
new First().run([1, 2])
new Second().run([1, 2])
