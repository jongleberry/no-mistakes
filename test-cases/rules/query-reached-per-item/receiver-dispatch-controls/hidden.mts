declare function write(): number;
abstract class Source {
  read() { return write() }
  run(ids: number[]) { for (const id of ids) this.read() }
}
class Cached extends Source { read() { return 0 } }
const Alias = Source
class Plain extends Alias {}
new Cached().run([1, 2])
new Plain().run([1, 2])

abstract class Stream {
  read() { return write() }
  run(ids: number[]) { for (const id of ids) this.read() }
}
class Buffered extends Stream { read() { return 0 } }
function mixin<T>(base: T) { return base }
class Live extends mixin(Stream) {}
new Buffered().run([1, 2])
new Live().run([1, 2])

abstract class Reader {
  read() { return write() }
  run(ids: number[]) { for (const id of ids) this.read() }
}
class Local extends Reader { read() { return 0 } }
function create() { return class extends Reader {} }
new Local().run([1, 2])
new (create())().run([1, 2])
