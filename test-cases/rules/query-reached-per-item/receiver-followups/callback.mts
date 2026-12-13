declare function write(): number
class View {
  static read() { return write() }
  read() { return 0 }
  static local() { return 0 }
  local() { return write() }
  static run(ids: number[]) {
    ids.forEach(function(this: View) { this.read() }, new View())
    ids.forEach(function(this: View) { this.local() }, new View())
    ids.forEach(() => this.read(), new View())
    ids.forEach(() => this.local(), new View())
  }
}
View.run([1, 2])
