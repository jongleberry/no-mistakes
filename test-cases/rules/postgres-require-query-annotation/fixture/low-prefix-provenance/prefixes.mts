import sql from "sql-template-strings";
import * as client from "@bench/db";
import { read, write } from "@bench/db";

declare const byId: boolean;
declare const kind: string;
declare const limit: number;
const filter = sql` WHERE kind = ${kind}`;

export function conditionalPositive() {
  const statement = byId ? sql`/* byId */ SELECT TRUE` : sql`/* bySlug */ SELECT TRUE`;
  read(statement);
}

export function conditionalCounterexample() {
  const statement = byId ? sql`/* conditionalBad */ SELECT TRUE` : sql`SELECT TRUE`;
  read(statement);
}

export function appendPositive() {
  const candidates = sql`/* scan */ SELECT id FROM items`.append(filter);
  write(candidates.append(sql` ORDER BY id LIMIT ${limit}`));
}

export function appendCounterexample() {
  const candidates = sql`SELECT id FROM items`.append(filter);
  write(candidates.append(sql` ORDER BY id LIMIT ${limit}`));
}

function forwardPositive(tx, statement) { return tx(statement); }
forwardPositive(read, sql`/* forwardedPositive */ SELECT TRUE`);

function forwardMixed(tx, statement) { return tx(statement); }
forwardMixed(read, sql`/* forwardedMixedGood */ SELECT TRUE`);
forwardMixed(read, sql`SELECT TRUE`);

function reflectPositive(...args) { return Reflect.apply(client.query, client, args); }
reflectPositive(sql`/* reflectedPositive */ SELECT TRUE`);

function reflectMixed(...args) { return Reflect.apply(client.query, client, args); }
reflectMixed(sql`/* reflectedMixedGood */ SELECT TRUE`);
reflectMixed(sql`SELECT TRUE`);
