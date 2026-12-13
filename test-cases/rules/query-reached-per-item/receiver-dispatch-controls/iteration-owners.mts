declare function write(): number
class Panel {
  static read() { return write() }
  read() { return 0 }
  static load() { return 0 }
  load() { return write() }
  static get entries() { return [] as number[] }
  static set entries(ids: number[]) {
    ids.forEach(function(this: Panel) {
      ids.forEach(() => this.read())
      ids.forEach(() => this.load())
    }, new Panel())
  }
}
Panel.entries = [1, 2]
