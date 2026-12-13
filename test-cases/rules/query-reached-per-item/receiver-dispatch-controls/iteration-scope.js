class Store {
  read() { return write() }
}
const rows = [1, 2]
rows.forEach(function () { this.read() }, new Store())
function visit(rows) {
  rows.map(function () { this.read() }, new Store())
}
visit({ map(callback) { callback.call({ read() { return 0 } }) } })
