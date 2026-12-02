import { query } from "@example/db";
import { viewSql } from "./helper";

void query(viewSql());
void query(
  `SELECT v.name FROM notes n JOIN view_inline v ON v.id = n.owner_id`,
);
