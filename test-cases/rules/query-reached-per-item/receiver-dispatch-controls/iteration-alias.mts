declare function write(): number
class Reader {
  static read() { return write() }
  read() { return 0 }
  load() { return write() }
  static run(ids: number[]) {
    const rows = ids
    rows['map'](function(this: Reader) { this.load() }, new Reader())
    rows.filter(function(this: Reader) {
      return rows.some(() => rows.some(() => this.read()))
    }, new Reader())
    rows.forEach(function(this: Reader) {
      rows.map(function(this: typeof Reader) { this.read() }, Reader)
    }, new Reader())
  }
}
Reader.run([1, 2])
