export async function run(db: any, name: string) {
  await db.query("BEGIN");
  await db.query("BEGIN;");
  await db.query("BEGIN ISOLATION LEVEL SERIALIZABLE; COMMIT; -- done");
  await db.query("ROLLBACK TO SAVEPOINT s; COMMIT");
  await db.query("/* tx */ BEGIN");
  await db.query("/* jobs/reset */ BEGIN; DELETE FROM jobs; COMMIT");
  await db.query(`/* jobs/list */ SELECT id FROM jobs WHERE name = '${name}'`);
}
