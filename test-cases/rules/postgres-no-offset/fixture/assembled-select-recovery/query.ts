import { query } from "@example/db";

export function completeSelect(filter: string) {
  return query(
    "SELECT id FROM entries WHERE active " +
      filter +
      " AND id NOT IN (SELECT id FROM blocked); SELECT ",
  );
}

export function incompleteSelect(filter: string) {
  return query(
    "SELECT id FROM entries WHERE active " +
      filter +
      " AND id NOT IN (SELECT id FROM uncertain) AND ",
  );
}
