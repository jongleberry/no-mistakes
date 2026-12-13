declare function write(): number;
abstract class Source {
  read(value = write()) { return value }
  run(ids: number[]) {
    for (const id of ids) this.read()
  }
}
class Cached extends Source { read() { return 0 } }
const Public = Cached
export { Public }
new Cached().run([1, 2])
