import { pool } from "./db";
import { withTransaction } from "./tx";

abstract class Repo {
  async lookup() { await pool.query("select 1") }
  run() {
    return withTransaction(pool, async () => {
      await this.lookup()
    })
  }
}
class Cached extends Repo { async lookup() {} }
class Regular extends Repo {}
new Cached().run()
new Regular().run()
