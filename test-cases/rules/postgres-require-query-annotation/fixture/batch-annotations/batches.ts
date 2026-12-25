export async function run(db: any, id: string) {
  await db.query("SELECT id FROM jobs");
  await db.query("BEGIN; DELETE FROM jobs");
  await db.query("/**/ SELECT id FROM jobs /* later */");
  await db.query(`BEGIN; DELETE FROM jobs WHERE id = '${id}'`);
}
