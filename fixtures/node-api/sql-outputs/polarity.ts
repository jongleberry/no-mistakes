import sql from "sql-template-strings";
import { read } from "db";

function visible(flag: boolean) {
  const q = sql`SELECT * FROM tiles`;
  if (flag) q.append(sql` WHERE visible`);
  read(q);
}

function hidden(flag: boolean) {
  const q = sql`SELECT * FROM tiles`;
  if (!flag) q.append(sql` WHERE visible`);
  read(q);
}
