import { Queue, Worker } from "glide-mq";

const NAME = "ruby";
const RANK = 2;
const named = { name: NAME };
const ranked = { name: "ranked", opts: { priority: RANK } };

const gems = new Queue("gems");
gems.add("plain", {});
export function scheduleName() {
  const NAME = "jade";
  gems.upsertJobScheduler("s", {}, named);
}
new Worker("gems", async (job) => {
  if (job.name === "plain" || job.name === "ruby") return 1;
});

const tiers = new Queue("tiers");
tiers.add("plain", {});
export function schedulePriority() {
  const RANK = 0;
  tiers.upsertJobScheduler("s", {}, ranked);
}
new Worker("tiers", async (job) => {
  if (job.name === "plain" || job.name === "ranked") return 1;
});
