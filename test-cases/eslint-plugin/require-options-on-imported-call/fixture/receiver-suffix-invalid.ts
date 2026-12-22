declare function getClient(): {
  responses: { create: (options?: object) => void };
  beta: { responses: { create: (options?: object) => void } };
  create: (options?: object) => void;
};
declare function getAsyncClient(): Promise<{
  responses: { create: (options?: object) => void };
  beta: { responses: { create: (options?: object) => void } };
}>;
declare const model: string;
declare const client: { responses: { create: (options?: object) => void } };

export async function dynamicReceivers() {
  // Static receiver (already matched)
  client.responses.create({ model });

  // Factory call result
  getClient().responses.create({ model });

  // Nested property of call result
  getClient().beta.responses.create({ model });

  // Awaited call result
  (await getAsyncClient()).responses.create({ model });

  // Nested property of awaited call result
  (await getAsyncClient()).beta.responses.create({ model });

  // Optional chaining and TS wrappers on dynamic receivers
  getClient()?.responses?.create?.({ model });
  (getClient() as ReturnType<typeof getClient>).responses.create({ model });
  getClient()["responses"]["create"]({ model });
  getClient().responses.create.call(null, { model });
  getClient().responses.create.apply(null, [{ model }]);

  // Aliased and destructured dynamic receivers
  const responses = getClient().beta.responses;
  responses.create({ model });
  const { create } = getClient().responses;
  create({ model });
  const send = getClient().responses.create;
  send({ model });
}

export class ClientWrapper {
  responses = { create: (_options?: object) => {} };
  client = { responses: { create: (_options?: object) => {} } };
  getClient = getClient;

  async run() {
    // this receiver shapes
    this.responses.create({ model });
    this.client.responses.create({ model });
    this.getClient().responses.create({ model });
    (await getAsyncClient()).responses.create({ model });
  }
}

export function afterExit() {
  return;
  getClient().responses.create({ model });
}

export function inFinally() {
  try {
    return 1;
  } finally {
    getClient().responses.create({ model });
  }
}

export function hoistedFn() {
  return helper();
  function helper() {
    getClient().responses.create({ model });
  }
}
