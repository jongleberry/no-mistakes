import { query } from "db";
import { changed, escaped, optional, viaChoice, mutable, shadowed, third, opaque, published, wrong, callback, asyncFilter, computed, defaulted, optionalTest, otherMethod } from "./rows.mts";
import { missing } from "./missing.mts";

{
  const row = changed.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
  query(`TRUNCATE ${row.name}`);
}

{
  const row = escaped.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = optional.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = viaChoice.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = mutable.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = shadowed.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = third.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = opaque.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = published.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = wrong.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = callback.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = asyncFilter.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = computed.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = defaulted.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = optionalTest.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = otherMethod.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

{
  const row = missing.find(item => item.id === "a");
  if (!row) throw new Error();
  query(`SELECT * FROM ${row.name}`);
}

export function relay(statement: string) {
  query(statement);
}
