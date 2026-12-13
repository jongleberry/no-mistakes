declare function write(): number
class Panel {
  static read() { return write() }
  read() { return 0 }
  static local() { return 0 }
  local() { return write() }
  static get rows() { return [] as number[] }
  static set rows(ids: number[]) {
    for (const id of ids) this.read()
    for (const id of ids) this.local()
    ids.forEach(() => this.read())
    ids.forEach(() => this.local())
  }
}
Panel.rows = [1, 2]
