import { query } from "@example/db";
import sql from "sql-template-strings";

export function sameLine(filter: string) {
  query(sql`SELECT id FROM entries OFFSET 1`); query("SELECT id FROM entries WHERE active " + filter + " ORDER BY id OFFSET 0");
}

export function grouped(filter: string) {
  return query(
    "SELECT account_id FROM entries GROUP BY account_id HAVING true " +
      filter +
      " AND count(*) > 0"
  );
}

export function scopedFunctions(filter: string) {
  query(
    "SELECT id FROM entries WHERE active " +
      filter +
      " AND EXISTS (SELECT 1 FROM entries WHERE id >= uuidv7() AND id <= uuidv7())"
  );
  return query(
    "SELECT account_id FROM entries GROUP BY account_id HAVING true " +
      filter +
      " AND max(id) >= uuidv7()"
  );
}


export function repeatedPredicates(filter: string) {
  return query(
    "SELECT id FROM entries WHERE active " +
      filter +
      " AND (id NOT IN (SELECT id FROM archived_entries) OR id NOT IN (SELECT id FROM ignored_entries))"
  );
}

export function quotedOffset(value: string) {
  return query(
    "SELECT id FROM entries WHERE note = '" +
      value +
      " OFFSET 10" +
      "'"
  );
}

export function dollarQuotedOffset(value: string) {
  return query(
    "SELECT id FROM entries WHERE note = $$" +
      value +
      " OFFSET 20" +
      "$$"
  );
}

export function commentedOffset(value: string) {
  query("SELECT id FROM entries /* " + value + " OFFSET 30" + " */");
  return query("SELECT id FROM entries -- " + value + " OFFSET 40");
}

export function manySuffixPieces(filter: string) {
  const q = sql`SELECT id FROM entries WHERE active`;
  q.append(
    filter +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " AND true" +
      " OFFSET 1"
  );
  return query(q);
}

export function nestedCount(filter: string) {
  return query(
    "SELECT id FROM entries WHERE active " +
      filter +
      " AND EXISTS (SELECT 1 FROM entries HAVING count(*) > 0)"
  );
}

export function fromTail(columns: string) {
  return query("SELECT " + columns + " FROM entries ORDER BY id OFFSET 1");
}

export function deferredAppend(filter: string) {
  const q = sql`SELECT id FROM entries`;
  function changeNote() {
    q.append(" WHERE note = '");
  }
  q.append(filter);
  q.append(" ORDER BY id OFFSET 2");
  return query(q);
}

export function independentShape(filter: string) {
  query("SELECT id FROM entries WHERE id NOT IN (SELECT id FROM archived_entries)"); query("SELECT id FROM entries WHERE active " + filter + " AND id NOT IN (SELECT id FROM ignored_entries)");
}

export function tokenBoundary(functionPrefix: string) {
  return query("SELECT " + functionPrefix + "lower(note)");
}

export function escapedString(filter: string) {
  return query("SELECT id FROM entries WHERE active " + filter + ' AND lower(note) = \'x\' AND lower(note) = \'y\'');
}

export function afterLineComment(filter: string) {
  return query("SELECT id FROM entries -- " + filter + "\n OFFSET 10");
}

export function deferredIdentifier(table: "retired_entries" | "ignored_entries", filter: string) {
  let q = "SELECT id FROM ";
  function changeTable() {
    q += table;
  }
  q += "entries";
  q += filter;
  return query(q);
}

export function afterStaticComment(filter: string) {
  return query("SELECT id FROM entries WHERE " + filter + " -- " + " OFFSET 10");
}

export function escapedShapeLine(filter: string) {
  return query("SELECT id FROM entries WHERE active " + filter + " \n AND lower(note) = 'x'");
}

export function continuedLineComment(filter: string) {
  return query("SELECT id FROM entries -- " + filter + "lower(note)\n OFFSET 3");
}

export function escapedTemplate(filter: string) {
  return query("SELECT id FROM entries WHERE active " + filter + ` AND lower(note) = 'x'\n AND lower(note) = 'y'`);
}

export function carriageReturnEndsComment(filter: string) {
  return query("SELECT id FROM entries -- " + filter + "note\r OFFSET 4");
}

export function recoveredFunctionBeforeMalformedStatement(filter: string) {
  return query("SELECT id FROM entries WHERE active " + filter + " AND lower(note) IS NULL; SELECT * FROM ");
}

export function staticTemplateSubstitutions(filter: string) {
  return query("SELECT id FROM entries WHERE active " + filter +
    ` AND lower(note) = '${"x"}' AND lower(note) = '${"y"}'`);
}

export function escapedStandaloneAppend(filter: string) {
  const q = sql`SELECT id FROM entries WHERE active`;
  q.append(filter);
  q.append(' AND lower(note) = \'x\'\n AND lower(note) = \'y\'');
  return query(q);
}
