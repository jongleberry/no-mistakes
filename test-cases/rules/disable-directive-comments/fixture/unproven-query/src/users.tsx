export const Note = () => <p>Don't</p>;
export function users(db: { query(text: string): unknown }) {
  db.query("SELECT id FROM users WHERE x = 1"); // no-mistakes-disable-line postgres-required-predicates: a search client
  db.query("SELECT id FROM users WHERE x = 2");
}
