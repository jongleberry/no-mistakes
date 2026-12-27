declare function getClient(): {
  responses: {
    create: (options?: object) => void;
    other: (options?: object) => void;
    sub: { create: (options?: object) => void };
  };
  beta: { responses: { create: (options?: object) => void } };
  other: { create: (options?: object) => void };
  create: (options?: object) => void;
  "foo.responses": { create: (options?: object) => void };
  [key: string]: { create: (options?: object) => void };
};
declare function getAsyncClient(): Promise<{
  responses: { create: (options?: object) => void };
  beta: { responses: { create: (options?: object) => void } };
  create: (options?: object) => void;
}>;
declare class ClientClass {
  responses: { create: (options?: object) => void };
}
declare const promiseVar: Promise<{ responses: { create: (options?: object) => void } }>;
declare const clientA: { responses: { create: (options?: object) => void } };
declare const clientB: { responses: { create: (options?: object) => void } };
declare const model: string;
declare const userId: string;
declare const dynamicKey: string;
declare function fallback(options?: object): void;

export async function cleanTwins() {
  getClient().responses.create({ model, safety_identifier: userId });
  getClient().beta.responses.create({ model, safety_identifier: userId });
  (await getAsyncClient()).responses.create({ model, safety_identifier: userId });
  (await getAsyncClient()).beta.responses.create({ model, safety_identifier: userId });
  const responses = getClient().beta.responses;
  responses.create({ model, safety_identifier: userId });
  const { create } = getClient().responses;
  create({ model, safety_identifier: userId });
}

export class CleanWrapper {
  responses = { create: (_options?: object) => {} };
  client = { responses: { create: (_options?: object) => {} } };
  create = (_options?: object) => {};

  run() {
    this.responses.create({ model, safety_identifier: userId });
    this.client.responses.create({ model, safety_identifier: userId });
    // Unrelated method directly on this
    this.create({ model });
  }
}

export async function nonMatchingAndUnsupported() {
  // Unrelated create calls must never match
  getClient().create({ model });
  getClient().other.create({ model });
  getClient().responses.other({ model });
  getClient().responses.sub.create({ model });
  (await getAsyncClient()).create({ model });

  // Property boundary preserved for literal dotted key
  getClient()["foo.responses"].create({ model });

  // Dynamic computed key stays unproven
  getClient()[dynamicKey].create({ model });

  // Unsupported dynamic roots stay quiet
  new ClientClass().responses.create({ model });
  (await promiseVar).responses.create({ model });

  // This logical receiver is checked and supplies the required key.
  (clientA || clientB).responses.create({ model, safety_identifier: userId });

  // Defaulted and reassigned destructures are not followed
  const { create: defaulted = fallback } = getClient().responses;
  defaulted({ model });
  let { create: reassigned } = getClient().responses;
  reassigned = fallback;
  reassigned({ model });

  // Private field access
  class WithPrivate {
    #responses = { create: (_options?: object) => {} };
    call() {
      this.#responses.create({ model });
    }
  }
  void WithPrivate;

  // Suppression
  // no-mistakes-disable-next-line require-options-on-imported-call
  getClient().responses.create({ model });
}
