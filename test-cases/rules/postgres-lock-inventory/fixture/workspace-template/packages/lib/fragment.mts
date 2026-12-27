export type Column = "entry.id" | "task.id" | "$1";

export function lookup(column: Column): string {
  return `SELECT id
    FROM records WHERE parent_id = ${column} LIMIT 1`;
}

export function locked(column: string) {
  return `SELECT id
    FROM records WHERE parent_id = ${column} FOR UPDATE`;
}

export const selection = "SELECT id FROM records FOR UPDATE";
