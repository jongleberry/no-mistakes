import { query } from "db";
import { shadow } from "./shadow.mts";
import { alias } from "./alias.mts";
import { write } from "./write.mts";
import { choose } from "./choose.mts";
import { optional } from "./optional.mts";
import { escape } from "./escape.mts";
import { filtering } from "./filtering.mts";
import { replaced } from "./replaced.mts";
import { missing } from "./missing.mts";

{
  const item = shadow.find(row => row.key === "a");
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.rel}`);
}

{
  const item = alias.find(row => row.key === "a");
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.rel}`);
}

{
  const item = write.find(row => row.key === "a");
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.rel}`);
}

{
  const item = choose.find(row => row.key === "a");
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.rel}`);
}

{
  const item = optional.find(row => row.key === "a");
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.rel}`);
}

{
  const item = escape.find(row => row.key === "a");
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.rel}`);
}

{
  const item = filtering.find(row => row.key === "a");
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.rel}`);
}

{
  const item = replaced.find(row => row.key === "a");
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.rel}`);
}

{
  const item = missing.find(row => row.key === "a");
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.rel}`);
}
query("DROP TABLE logs");
