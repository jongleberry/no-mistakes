import { read, withTransaction } from "@data-stores/psql";

export async function guardedA(): Promise<void> {
  await read("SELECT 1");
  await guardedB(false);
}

async function guardedB(flag: boolean): Promise<void> {
  if (flag) await guardedA();
}

export async function plainA(): Promise<void> {
  await read("SELECT 1");
  await plainB();
}

async function plainB(): Promise<void> {
  await plainA();
}

export async function outer(): Promise<void> {
  const walk = async (done: boolean): Promise<void> => {
    await read("SELECT 1");
    if (!done) return walk(true);
  };
  const visit = async function visit(done: boolean): Promise<void> {
    await read("SELECT 1");
    if (!done) return visit(true);
  };
  await walk(false);
  await visit(false);
}

export async function maybeCall(replacement?: () => Promise<void>): Promise<void> {
  await read("SELECT 1");
  const selected = replacement ?? maybeCall;
  await selected();
}

export async function nestedExit(stop: boolean, failed = false): Promise<void> {
  await read("SELECT 1");
  if (stop) {
    if (failed) throw new Error("stop");
  }
  await nestedExit(true);
}

async function left(): Promise<void> {
  await dispatch();
}
async function right(): Promise<void> {
  await dispatch();
}

export async function dispatch(options?: { next?: () => Promise<void> }): Promise<void> {
  await read("SELECT 1");
  const source = options ?? { next: left };
  const next = source.next ?? right;
  await next();
}

export async function inTransaction(tx?: { run(sql: string): Promise<void> }): Promise<void> {
  if (!tx) {
    return withTransaction(async function (client) {
      return inTransaction(client);
    });
  }
  await tx?.run("BEGIN");
  await read("SELECT 1");
}
