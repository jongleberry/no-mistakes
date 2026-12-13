import { FlowProducer, Queue, Worker } from "glide-mq";

const queue = new Queue("events");
const worker = new Worker("events", async () => {});
void worker;
const flow = new FlowProducer();

// Item 10: scoped const mode resolution (shadowing must not leak across scopes).
const MODE = "debounce";
const MODE_ALIAS = MODE;
const TPL_MODE = `debounce`;

export async function scopedModeCases(): Promise<void> {
  await queue.add("outer-mode-finding", {}, { deduplication: { id: "s1", mode: MODE, ttl: 1000 } });
  await queue.add("alias-mode-finding", {}, { deduplication: { id: "s2", mode: MODE_ALIAS, ttl: 1000 } });
  await queue.add("template-mode-finding", {}, { deduplication: { id: "s3", mode: TPL_MODE, ttl: 1000 } });
  {
    const MODE = "simple";
    await queue.add("shadowed-mode-clean", {}, { deduplication: { id: "s4", mode: MODE, ttl: 1000 } });
  }
  let mutableMode = "debounce";
  mutableMode = "simple";
  await queue.add("mutable-mode-abstain", {}, { deduplication: { id: "s5", mode: mutableMode, ttl: 1000 } });
}

// Item 11: abstain when options, deduplication, or spread bindings are mutated.
export async function mutatedBindingCases(): Promise<void> {
  const mutatedOpts: { deduplication?: object } = {
    deduplication: { id: "m1", mode: "debounce", ttl: 1000 },
  };
  mutatedOpts.deduplication = undefined;
  await queue.add("mutated-opts", {}, mutatedOpts);

  const mutatedDedup: { id: string; mode: string; ttl: number } = {
    id: "m2",
    mode: "debounce",
    ttl: 1000,
  };
  mutatedDedup.mode = "simple";
  await queue.add("mutated-dedup", {}, { deduplication: mutatedDedup });

  const mutatedSpread = { mode: "debounce", ttl: 1000 };
  Object.assign(mutatedSpread, { mode: "simple" });
  await queue.add("mutated-spread", {}, { deduplication: { id: "m3", ...mutatedSpread } });

  const aliasedDedup = { id: "m4", mode: "debounce", ttl: 1000 };
  const dedupAlias = aliasedDedup;
  Reflect.set(dedupAlias, "mode", "simple");
  await queue.add("mutated-alias-dedup", {}, { deduplication: aliasedDedup });

  const destructuredOpts = { deduplication: { id: "m5", mode: "debounce", ttl: 1000 } };
  ({ d: destructuredOpts.deduplication } = { d: { id: "m5", mode: "simple", ttl: 1000 } });
  await queue.add("mutated-destructured-opts", {}, destructuredOpts);

  const updatedDedup = { id: "m6", mode: "debounce", ttl: 1000 };
  updatedDedup.ttl++;
  await queue.add("mutated-update-dedup", {}, { deduplication: updatedDedup });

  const castMutated = { id: "m7", mode: "debounce", ttl: 1000 };
  (castMutated as { mode: string }).mode = "simple";
  await queue.add("mutated-cast-dedup", {}, { deduplication: castMutated });

  const deletedDedup: { id: string; mode?: string; ttl: number } = {
    id: "m8",
    mode: "debounce",
    ttl: 1000,
  };
  delete deletedDedup.mode;
  await queue.add("mutated-delete-dedup", {}, { deduplication: deletedDedup });

  const arrMutated = { id: "m9", mode: "debounce", ttl: 1000 };
  const restMutated = { id: "m10", mode: "debounce", ttl: 1000 };
  [arrMutated.mode = "simple", ...restMutated.id] = ["simple"];
  await queue.add("mutated-array-target", {}, { deduplication: arrMutated });
  await queue.add("mutated-array-rest-target", {}, { deduplication: restMutated });

  const objRestMutated: { id: string; mode: string; ttl: number; extra?: object } = {
    id: "m11",
    mode: "debounce",
    ttl: 1000,
  };
  ({ ...objRestMutated.extra } = { a: 1 });
  await queue.add("mutated-obj-rest-target", {}, { deduplication: objRestMutated });

  const arrNoRest = { id: "m12", mode: "debounce", ttl: 1000 };
  [arrNoRest.mode] = ["simple"];
  await queue.add("mutated-array-no-rest", {}, { deduplication: arrNoRest });

  const nonNullMutated: { id: string; mode?: string; ttl: number } = {
    id: "m13",
    mode: "debounce",
    ttl: 1000,
  };
  nonNullMutated.mode! = "simple";
  await queue.add("mutated-non-null", {}, { deduplication: nonNullMutated });

  const chainMutated: { deduplication?: { id: string; mode: string; ttl: number } } = {
    deduplication: { id: "m14", mode: "debounce", ttl: 1000 },
  };
  (chainMutated?.deduplication as { mode: string }).mode = "simple";
  await queue.add("mutated-chain-opts", {}, chainMutated);
}

// Batch 3 & 4: known-absent options and non-object literal const dedup stay clean.
const ABSENT_OPTS = undefined;
const NULL_OPTS = null;
const NULL_OPTS_ALIAS = NULL_OPTS;
const NULL_DEDUP = null;
const STR_DEDUP = "id-only";

// Namespace constant with the same name must not mask the outer options constant.
const nsShadowedOpts = { deduplication: { id: "ns1", mode: "debounce", ttl: 1000 } };
namespace Defaults {
  export const nsShadowedOpts = undefined;
}
void Defaults;

// Merged namespace exports must not fall back to outer bindings; private locals stay block-scoped.
const mergedNsOpts = { deduplication: { id: "mns1", mode: "debounce", ttl: 1000 } };
namespace MergedJobs {
  export const mergedNsOpts = {};
}
namespace MergedJobs {
  export async function runMerged(): Promise<void> {
    await queue.add("merged-ns-export-abstain", {}, mergedNsOpts);
  }
}
void MergedJobs;

const privateNsOpts = { deduplication: { id: "pns1", mode: "debounce", ttl: 1000 } };
namespace PrivateJobs {
  const privateNsOpts = {};
  void privateNsOpts;
}
namespace PrivateJobs {
  export async function runPrivate(): Promise<void> {
    await queue.add("merged-ns-private-finding", {}, privateNsOpts);
  }
}
void PrivateJobs;

export async function absentAndNonObjectCases(): Promise<void> {
  await queue.add("inline-undef-opts", {}, undefined);
  await queue.add("inline-null-opts", {}, null as unknown as object);
  await queue.add("const-undef-opts", {}, ABSENT_OPTS);
  await queue.add("const-null-opts", {}, NULL_OPTS_ALIAS as unknown as object);
  await queue.add("const-null-dedup", {}, { deduplication: NULL_DEDUP as unknown as object });
  await queue.add("const-str-dedup", {}, { deduplication: STR_DEDUP as unknown as object });
  await queue.add("namespace-shadowed-opts-finding", {}, nsShadowedOpts);
  const q1 = new Queue("q-undef", undefined);
  const q2 = new Queue("q-null", null as unknown as object);
  void q1;
  void q2;
}

// Item 9: repeated identifier spreads in addBulk stay bounded.
const b0 = [{ name: "bomb-job", data: {}, opts: {} }];
const b1 = [...b0, ...b0];
const b2 = [...b1, ...b1];
const b3 = [...b2, ...b2];
const b4 = [...b3, ...b3];
const b5 = [...b4, ...b4];
const b6 = [...b5, ...b5];
const b7 = [...b6, ...b6];

export async function bulkSpreadBombCase(): Promise<void> {
  await queue.addBulk(b7);

  const mutatedBulkJobs = [
    {
      name: "mutated-bulk-mode",
      data: {},
      opts: { deduplication: { id: "mb1", mode: "debounce", ttl: 1000 } },
    },
  ];
  mutatedBulkJobs[0].opts.deduplication.mode = "simple";
  await queue.addBulk(mutatedBulkJobs);
}

// Item 12 & Batch 3: mutated identifier child abstains; shared child analyzed once.
export async function flowChildCases(): Promise<void> {
  const mutatedChild: { name: string; queueName: string; data: object; opts: object } = {
    name: "mutated-child",
    queueName: "events",
    data: {},
    opts: { deduplication: { id: "fc-mut", mode: "debounce", ttl: 100 } },
  };
  mutatedChild.opts = {};
  await flow.add({
    name: "parent-mutated-child",
    queueName: "events",
    data: {},
    opts: {},
    children: [mutatedChild],
  });

  const sharedChild = {
    name: "shared-child",
    queueName: "events",
    data: {},
    opts: { deduplication: { id: "fc-shared", mode: "debounce", ttl: 100 } },
  };
  await flow.add({
    name: "parent-shared-child",
    queueName: "events",
    data: {},
    opts: {},
    children: [sharedChild, sharedChild],
  });
}
