export const READ = "SELECT id FROM tasks";

export function lease({ query }) {
  return query(`
    SELECT id FROM tasks
    FOR UPDATE NOWAIT
  `);
}
