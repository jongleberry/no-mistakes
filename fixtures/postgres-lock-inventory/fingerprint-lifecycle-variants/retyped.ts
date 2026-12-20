import { query } from "@example/db";

export function run(firstSql: string, secondSql: string) {
  void query<Envelope<UpdatedRow>>(firstSql);
  return query(secondSql);
}
