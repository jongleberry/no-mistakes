import { Queue, Worker } from "glide-mq";

const inline = new Queue("inline");
inline.add("plain", {});
export function inlineArms(flag) {
  inline.upsertJobScheduler(
    "s",
    {},
    flag ? { name: "armA", opts: { priority: 2 } } : { name: "armB", opts: { priority: 2 } },
  );
}
new Worker("inline", async (job) => {
  if (job.name === "plain" || job.name === "armA" || job.name === "armB") return 1;
});

const locals = new Queue("locals");
const first = { name: "localA", opts: { priority: 2 } };
const second = { name: "localB", opts: { priority: 2 } };
locals.add("plain", {});
export function localArms(flag) {
  locals.upsertJobScheduler("s", {}, flag ? first : second);
}
new Worker("locals", async (job) => {
  if (job.name === "plain" || job.name === "localA" || job.name === "localB") return 1;
});

const halves = new Queue("halves");
halves.add("plain", {});
export function halfNamed(flag) {
  halves.upsertJobScheduler(
    "s",
    {},
    flag ? { name: "half", opts: { priority: 2 } } : { opts: { priority: 2 } },
  );
}
new Worker("halves", async (job) => {
  if (job.name === "plain" || job.name === "half") return 1;
});

const opaques = new Queue("opaques");
opaques.add("plain", {});
opaques.add("rushed", {}, { priority: 3 });
export function opaqueArm(flag, template) {
  opaques.upsertJobScheduler("s", {}, flag ? { name: "known", opts: { priority: 2 } } : template);
}
new Worker("opaques", async (job) => {
  if (job.name === "plain" || job.name === "rushed" || job.name === "known") return 1;
});
