declare function write(): number;
abstract class Base {
  read() { return 0 }
  run(ids: number[]) { ids.forEach(() => this.read()) }
}
class Regular extends Base {}
class Once extends Base {
  read() { return write() }
  run(ids: number[]) { this.read() }
}
new Regular().run([1, 2])
new Once().run([1, 2])
