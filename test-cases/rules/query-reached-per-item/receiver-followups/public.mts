declare function write(): number
abstract class Source {
  read() { return write() }
  run(ids: number[]) { for (const id of ids) this.read() }
}
export namespace Library {
  export class Cached extends Source {
    read() { return 0 }
    static warm() { new Cached().run([1, 2]) }
  }
  Cached.warm()
}
