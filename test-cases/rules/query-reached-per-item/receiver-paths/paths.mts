declare function write(): number;

abstract class Quiet {
  read() { return 0 }
  run(ids: number[]) { for (const id of ids) this.read() }
}
export class Live extends Quiet { read() { return write() } }
new Live().run([1, 2])

class Source { read() { return write() } }
class Direct extends Source {
  run(ids: number[]) { for (const id of ids) super.read() }
}
new Direct().run([1, 2])
