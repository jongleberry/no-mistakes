import { beginTransaction } from "@example/db";
import * as defaults from "@external/defaults";
import * as member from "@external/member";
import * as indexed from "@external/indexed";
import * as plain from "@external/plain";

export async function process(id: string, statement: string) {
  await using query = await beginTransaction();
  await defaults.fixed(id, 600, { query });
  await defaults.dynamic(id, 600, { query }, statement);
  await defaults.forward(id, 600, { query });
  await defaults.opaque(id, 600, { query });
  await member.fixed(id, true, { query: query, user: id, kind: "start" });
  await member.dynamic(id, true, { query: query, user: id, kind: "start" }, statement);
  await member.forward(id, true, { query: query, user: id, kind: "start" });
  await member.opaque(id, true, { query: query, user: id, kind: "start" });
  await indexed.fixed(query, id, true);
  await indexed.dynamic(query, id, true, statement);
  await indexed.forward(query, id, true);
  await indexed.opaque(query, id, true);
  await plain.fixed(query, { runId: id });
  await plain.dynamic(query, { runId: id }, statement);
  await plain.forward(query, { runId: id });
  await plain.opaque(query, { runId: id });
}
