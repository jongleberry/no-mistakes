import { query, sql as tag } from "@example/db";
query(tag.unsafe`DELETE FROM users WHERE ${tag.join(parts, tag.fragment` AND `)}`);
query(tag.unsafe`SELECT ${tag.raw(column)} FROM users`);
query(tag.unsafe`SELECT * FROM users ${tag.fragment`FOR UPDATE`}`);
query(tag.fragment`BEGIN`);
query(tag.unsafe`SELECT * FROM users WHERE id = ${id}`);
