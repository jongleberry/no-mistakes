import { FlowProducer, Queue } from "bullmq";

declare const passedOptions: Record<string, unknown>;

const mail = new Queue("mail");
export const digest = new Queue("digest", { defaultJobOptions: passedOptions });
export const east = new Queue("shared", { defaultJobOptions: { attempts: 3 } });
export const west = new Queue("shared", { defaultJobOptions: { priority: 1 } });

await mail.add("open-options", {}, passedOptions);
await digest.add("open-defaults", {});
const flow = new FlowProducer();
await flow.add({ name: "ambiguous-defaults", queueName: "shared", data: {} });

await mail.add("judged-clean", {}, { attempts: 3 });
await digest.add("judged-clean", {}, { attempts: 3 });
// no-mistakes-disable-next-line queues-check: The caller always passes attempts.
await mail.add("suppressed", {}, passedOptions);

declare const collector: { add(name: string, data: object, options: object): void };
collector.add("not-a-queue", {}, passedOptions);

const tuned = new Queue("tuned", { defaultJobOptions: { attempts: 3 } });
const mixed = new Queue("mixed", { defaultJobOptions: { ...passedOptions, attempts: 3 } });
await mail.add("sets-the-option", {}, { ...passedOptions, attempts: 3 });
await tuned.add("queue-sets-the-option", {}, passedOptions);
await mixed.add("queue-sets-the-option", {});
await digest.add("open-defaults-second", {});
