import { query } from "@example/db";

// A forwarding helper whose SQL argument is the second one.
function forward(tx: typeof query, statement: any) {
  return tx(statement);
}

// The write in the named object is judged, as it is passed plainly.
export async function forwardedWrite(id: string) {
  const request = { text: "EXPLAIN ANALYZE DELETE FROM jobs WHERE id = $1", values: [id] };
  await forward(query, request);
}

// A read stays quiet.
export async function forwardedRead(id: string) {
  const request = { text: "SELECT id FROM jobs WHERE id = $1", values: [id] };
  await forward(query, request);
}

// A sibling scope with a same-named parameter cannot discard the write.
function reset() {
  request.text = "ROLLBACK";
}
function other(request: { text: string }) {
  void request;
}
const request = { text: "SELECT 1" };

export async function parkedWrite() {
  other({ text: "SELECT 2" });
  await query(request);
}
