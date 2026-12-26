import type { TxExecutor } from "@example/db";

type OtherClient = (text: string) => void;
function log({ run }: { run: TxExecutor | OtherClient }) {
  run("BEGIN");
}
log({ run: console.log });

function overridden(client: TxExecutor & { write: OtherClient }) {
  client("BEGIN");
  client.write("BEGIN");
}
