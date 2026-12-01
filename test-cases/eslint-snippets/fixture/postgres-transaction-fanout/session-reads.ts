import { withTransaction as run, read } from "@example/db";

declare const log: (value: unknown) => void;
declare const escapeSession: (value: unknown) => void;
declare const key: string;
declare const source: Record<string, unknown>;
declare const list: unknown[];

type Session = {
  id: string;
  count: number;
  tags: unknown[];
  query: typeof read;
  reset: () => void;
  Helper: new () => unknown;
  tag: (strings: TemplateStringsArray) => void;
};

function claim({ query }) {
  return query("UPDATE jobs SET claimed = true");
}

const record = async (options) => {
  await options.query("INSERT INTO job_events DEFAULT VALUES");
};

// Positive: harmless non-computed property reads beside concurrent queries.
await run(async (session: Session) => {
  const id = session.id;
  log(id);
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  const id = session?.id;
  log(session.id);
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  const id = (session as Session).id;
  const trimmed = session.id.trim();
  log(id + trimmed);
  await Promise.all([claim({ query: session.query }), record({ query: session.query })]);
});

await require("@example/db").withTransaction(async (session: Session) => {
  let copy = "";
  copy = session.id;
  const meta = { id: session.id, empty: !session.id };
  log([copy, meta]);
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

// Counterexamples: writes, mutating/direct calls, computed accesses, and escapes.
await run(async (session: Session) => {
  session.id = "mutated";
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  session.count++;
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  delete (session as Partial<Session>).id;
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  ({ a: session.id } = source as { a: string });
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  ({ a: session.id = "fallback" } = source as { a?: string });
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  [session.id] = list as [string];
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  [...session.tags] = list;
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  for (session.id of list as string[]) {
    log(session.id);
  }
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  for (session.id in source) {
    log(session.id);
  }
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  session.reset();
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  session?.reset();
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  (session?.reset)();
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  new session.Helper();
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  session.tag`SELECT 1`;
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  const value = (session as Record<string, unknown>)[key];
  log(value);
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  const value = (session as Record<string, unknown>)[`${key}`];
  log(value);
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  escapeSession(session);
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  const alias = session;
  log(alias);
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  const cloned = { ...session };
  log(cloned);
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await run(async (session: Session) => {
  const q = session.query;
  log(q);
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});
