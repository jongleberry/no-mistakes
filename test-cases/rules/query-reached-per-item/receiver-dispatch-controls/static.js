class Source { static read() { return write() } }
class Cached extends Source {
  static get read() { return () => 0 }
  static run(ids) {
    for (const id of ids) this.read()
  }
}
Cached.run([1, 2])

class Inherited extends Source {
  static run(ids) {
    for (const id of ids) this.read()
  }
}
Inherited.run([1, 2])
