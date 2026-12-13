declare function write(): number
class Fallback { read() { return write() } }
class Collection {
  reader = { read() { return 0 } }
  forEach(callback: (this: { read(): number }) => void, fallback: Fallback) {
    callback.call(this.reader)
  }
}
const collection = new Collection()
collection.forEach(function(this: Fallback) { this.read() }, new Fallback())
