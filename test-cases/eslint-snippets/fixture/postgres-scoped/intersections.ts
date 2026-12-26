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
