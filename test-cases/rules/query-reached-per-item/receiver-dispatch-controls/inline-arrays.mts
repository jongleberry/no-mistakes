declare function write(): number
class Reader { load() { return write() } }
;[1, 2].forEach(function(this: Reader) { this.load() }, new Reader())
;([1, 2] as number[])['map'](function(this: Reader) { this.load() }, new Reader())
const rows = [1, 2]
rows.forEach(function(this: Reader, value, index, items) { this.load() }, new Reader())
const values = [3, 4]
values.some(function(this: Reader, ...args) { return this.load() }, new Reader())
