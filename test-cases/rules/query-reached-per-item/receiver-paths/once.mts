declare function write(): number;

abstract class Base {
  read() { return 0 }
  run(ids: number[]) { for (const id of ids) this.read() }
}
class Once extends Base {
  read() { return write() }
  run(ids: number[]) { this.read() }
}
new Once().run([1, 2])
