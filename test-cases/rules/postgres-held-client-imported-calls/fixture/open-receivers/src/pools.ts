import { Pool } from "pg";
import { withTransaction } from "./tx";

const first = new Pool()
const second = new Pool()
const shared = new Pool()
abstract class Batch {
  heldPool() { return first }
  queryPool() { return second }
  run() {
    return withTransaction(this.heldPool(), async () => {
      const target = this.queryPool()
      await target.query("select 1")
    })
  }
}
class HeldOverride extends Batch { heldPool() { return shared } }
class QueryOverride extends Batch { queryPool() { return shared } }
new HeldOverride().run()
new QueryOverride().run()
