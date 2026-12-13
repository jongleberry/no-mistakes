declare function write(): number
abstract class Sink {
  set entries(ids: number[]) { for (const id of ids) write() }
}
class Silent extends Sink {
  set entries(ids: number[]) { void super.entries }
}
new Silent().entries = [1, 2]
