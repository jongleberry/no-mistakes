import { withTransaction as run, read } from "@example/db";
import * as database from "@example/db";
import { withTransaction as runUnrelated } from "@example/unrelated";

function claim({ query }) {
  return query("UPDATE jobs SET claimed = true");
}

const record = async (options) => {
  await options.query("INSERT INTO job_events DEFAULT VALUES");
};
const recordJob = record;

await run(async ({ query: executor }) => {
  await Promise.all([claim({ query: executor }), recordJob({ query: executor })]);
  await claim({ query: executor });
  await record({ query: executor });
  await Promise.all([claim({ query: executor }), record({ query: read })]);
});

await database.withTransaction(async (session) => {
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
});

await runUnrelated(async ({ query }) => {
  await Promise.all([claim({ query }), record({ query })]);
});

await run(async ({ query: outer }) => {
  await run(async ({ query: inner }) => {
    await Promise.all([claim({ query: outer }), record({ query: inner })]);
  });
});

await run(async ({ query }) => {
  const Promise = { all: (items) => items };
  await Promise.all([claim({ query }), record({ query })]);
});

declare const optionKey: string;

await run(async ({ query }) => {
  await Promise.all([claim({ query, [optionKey]: read }), record({ query })]);
  await Promise.all([claim({ ...fallback, query }), record({ query })]);
});

await run(async (session) => {
  session.query = read;
  await Promise.all([session.query("SELECT 1"), session.query("SELECT 2")]);
  await Promise.all([claim({ query: session.query }), record({ query: session.query })]);
});

await run(async ({ query }) => {
  // no-mistakes-disable-next-line postgres-no-unbounded-query-fanout
  await Promise.all([claim({ query }), record({ query })]);
});

await database.withTransaction(async (session) => {
  await Promise.all([claim({ query: session.query }), record({ query: session.query })]);
});
