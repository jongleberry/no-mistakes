declare function write(): number
abstract class Task {
  run(ids: number[]) { for (const id of ids) write() }
}
class Idle extends Task {
  run(ids: number[]) { void super.run }
}
new Idle().run([1, 2])
