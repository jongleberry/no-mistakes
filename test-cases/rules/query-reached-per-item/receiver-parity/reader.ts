declare function write(): number
class Reader { load() { return write() } }
const rows = [1, 2]
rows.forEach(function(this: Reader) { this.load() }, new Reader())
type Values = number[]
function visit(values: Values) {
  const copy = values
  copy.map(function(this: Reader) { this.load() }, new Reader())
}
visit([1, 2])
