export function viewSql() {
  return `
    SELECT v.name
    FROM notes n
    JOIN view_helper v ON v.id = n.owner_id
  `;
}
