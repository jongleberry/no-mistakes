import { query } from "@example/db";

export function booleanTextIsNotBlank() {
  let q = "SELECT falsenull.id FROM LATERAL (SELECT * FROM posts) AS falsenull WHERE ";
  q += false;
  q += "null IS NOT NULL";
  return query(q);
}

export function falsyLeftOfAndIsNotBlank() {
  let q = "SELECT falsenull.id FROM LATERAL (SELECT * FROM posts) AS falsenull WHERE ";
  q += false && "";
  q += "null IS NOT NULL";
  return query(q);
}

export function blankStringStaysBlank() {
  let q = "SELECT p.id FROM LATERAL (SELECT * FROM posts) AS p WHERE ";
  q += "";
  q += "p.id > 0";
  return query(q);
}
