import { query } from "./db";
import { missing } from "./absent";

const size = 0x10;
query(`SELECT 1 LIMIT ${size}`);
query(`SELECT 1 LIMIT ${size} OFFSET ${true ? size : 0}`);

function unknown(size: number, options?: { size: number }) {
  const alias = size;
  let count = 4;
  count = size;
  query(`SELECT 1 LIMIT ${size}`);
  query(`SELECT 1 LIMIT ${alias}`);
  query(`SELECT 1 LIMIT ${count}`);
  query(`SELECT 1 LIMIT ${options?.size}`);
  query(`SELECT 1 LIMIT ${options ? size : 2}`);
  query(`SELECT 1 LIMIT ${missing}`);
}

query(`SELECT x.id, y.id FROM books b
  JOIN shelves x ON x.id = b.shelf_id
  JOIN shelves y ON y.id = b.shelf_id LIMIT ${size}`);
