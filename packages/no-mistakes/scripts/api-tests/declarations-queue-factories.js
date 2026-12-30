const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("queue factory configuration selectors are public and exported", () => {
  const types = readFileSync(join(packageRoot, "queue-factory-types.d.ts"), "utf8");
  for (const name of [
    "QueueFactoryArgument",
    "QueueFactoryPropertyArgument",
    "QueueEnqueueFactoryBase",
    "QueueEnqueueFactoryOptions",
    "QueueFactoriesOptions",
    "QueueFactories",
    "QueueJobRetentionKey",
    "QueueUnboundedJobRetentionOptions",
    "QueueUnboundedJobRetentionConfig",
    "QueueJobStateAsRecordOptions",
    "QueueJobStateAsRecordConfig",
    "QueueIncludeTestsConfig",
  ]) {
    assert.match(types, new RegExp(`export (?:type|interface) ${name}\\b`));
  }
  assert.match(types, /arg: number;/);
  assert.match(types, /property: string;/);
  assert.match(types, /job: QueueFactoryArgument;/);
  assert.match(types, /queue: QueueFactoryArgument; queueName\?: never/);
  assert.match(types, /queueName: string; queue\?: never/);
  assert.match(types, /defaults\?: QueueFactoryArgument;/);
  assert.match(types, /optionsOnReturnedCall\?: number;/);
  assert.match(types, /options\?: QueueFactoryArgument;/);
  for (const file of ["types.d.ts", "index.d.ts"]) {
    assert.match(
      readFileSync(join(packageRoot, file), "utf8"),
      /export type \* from "\.\/queue-factory-types";/,
    );
  }
});

test("graph declarations expose the queue name of a shared queue job", () => {
  for (const file of ["traversal-types.d.ts", "flow-types.d.ts"]) {
    const declarations = readFileSync(join(packageRoot, file), "utf8");
    assert.match(declarations, /queueName\?: string;/, file);
  }
});

test("queueCheck can return Messenger diagnostics by default", () => {
  const types = readFileSync(join(packageRoot, "index-queues.d.ts"), "utf8");
  assert.match(
    types,
    /export type QueueCheckResult = QueueCheckFinding\[\] \| WithInvocationResult<QueueCheckReport>/,
  );
  assert.match(types, /Promise<QueueCheckResult>/);
  assert.doesNotMatch(types, /Promise<QueueCheckFinding\[\]>/);
});
