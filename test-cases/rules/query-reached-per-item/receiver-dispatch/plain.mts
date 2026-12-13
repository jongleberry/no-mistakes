declare function write(): number;
function load(fn: () => number) { return fn() }
class Reader {
  read(page = load(write)) { return page }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
new Reader().run([1, 2])
