import type { TxExecutor as Run } from "@example/db";

function plain(run: Run & { label: string }) {
  return run("BEGIN");
}

function wrapped(run: Readonly<({ label: string } & Run)>) {
  return run("BEGIN");
}

function generic(run: Run<string> & { readonly label: string }) {
  return run("BEGIN");
}

function destructured({ run }: { run: Run & {} } & { label: string }) {
  return run("BEGIN");
}

function other(run: Other & { label: Run }) {
  return run("BEGIN");
}

function container(run: Box<Run>) {
  return run("BEGIN");
}

function log(run: Run & any) { run("BEGIN"); }
log(console.log);
function uncertain(run: unknown & Run) { run("BEGIN"); }
function impossible(run: Readonly<Run & (never)>) { run("BEGIN"); }

function overlap({ run }: { run: Run } & { run: any }) { run("BEGIN"); }
function overlapMember(options: { run: unknown } & { run: Run }) { options.run("BEGIN"); }
function overlapNever({ run }: { run: Run } & { run: never }) { run("BEGIN"); }

type Opaque = any;
type Indirect = Opaque;
function alias(run: Run & Indirect) { run("BEGIN"); }
alias(console.log);
function aliasedMember({ run }: { run: Run } & { run: Opaque }) { run("BEGIN"); }
type Circular = Circular;
function cyclic(run: Run & Circular) { run("BEGIN"); }
type Identity<T> = T;
function substituted(run: Run & Identity<any>) { run("BEGIN"); }
substituted(console.log);
type Extra = { run: any };
function hiddenField({ run }: { run: Run } & Extra) { run("BEGIN"); }
function hiddenMember(options: Extra & { run: Run }) { options.run("BEGIN"); }
function typeParameter<T>(run: Run & T) { run("BEGIN"); }
typeParameter<any>(console.log);
function indexed(run: Run & Extra["run"]) { run("BEGIN"); }
import type { ImportedOpaque } from "./opaque-types";
function imported(run: Run & ImportedOpaque) { run("BEGIN"); }
imported(console.log);
function override(client: Run & { query: any }) { client.query("BEGIN"); }
function overridden(run: Run & { query: any }) { run("BEGIN"); }
import type { TxExecutor as OtherRun } from "@example/db";
function provenUnion({ run }: { run: Run | OtherRun }) { run("BEGIN"); }
function opaqueUnion({ run }: { run: Run | any }) { run("BEGIN"); }
function aliasOverride(client: Run & { query: any }) {
  const copy = client;
  copy.query("BEGIN");
}
function queryOpaque(client: Run & unknown) { client.query("BEGIN"); }
