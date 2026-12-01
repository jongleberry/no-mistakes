import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function projections() {
  query(`WITH user_data AS (SELECT * FROM users LIMIT 1)
    SELECT v.* FROM view_users_public v JOIN user_data ON user_data.id = v.id`);

  query(`SELECT c.id, c.name FROM users u
    JOIN LATERAL (SELECT * FROM users WHERE id = u.id) c ON true`);

  query(`SELECT c.id FROM users u
    CROSS JOIN LATERAL (SELECT p.* FROM users p WHERE p.id = u.id LIMIT 1) c`);

  query(`WITH user_data AS (SELECT * FROM users LIMIT 1)
    SELECT user_data.* FROM user_data`);

  query(`SELECT c.* FROM users u
    CROSS JOIN LATERAL (SELECT p.* FROM users p WHERE p.id = u.id LIMIT 1) c`);
}

export function builder(extra: SQLStatement) {
  query(sql`SELECT c.id FROM users u
    JOIN LATERAL (SELECT * FROM unknown_users WHERE id = u.id) c ON true`.append(extra));

  query(sql`WITH user_data AS (SELECT * FROM users LIMIT 1)
    SELECT user_data.id FROM user_data`.append(extra));
}
