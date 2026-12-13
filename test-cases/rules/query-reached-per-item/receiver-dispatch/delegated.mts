declare function write(): number;
function load(fn: () => number) { return fn() }
abstract class Reader {
  read(page = load(write)) { return page }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class Child extends Reader { read() { return super.read() } }
new Child().run([1, 2])
