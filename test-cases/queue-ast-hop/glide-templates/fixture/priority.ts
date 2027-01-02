import { Queue } from "glide-mq";

const local = new Queue("local");
const localTemplate = { name: "localRanked", opts: { priority: 3 } };
local.add("localPlain", {});
local.upsertJobScheduler("repeat", {}, localTemplate);

const branch = new Queue("branch");
const rushed = { opts: { priority: 2 } };
const calm = { opts: {} };
branch.add("branchPlain", {});
export function pick(flag: boolean) {
  branch.upsertJobScheduler("repeat", {}, flag ? rushed : calm);
}

const open = new Queue("open");
open.add("openPlain", {});
open.add("openRushed", {}, { priority: 4 });
export function opaque(template) {
  open.upsertJobScheduler("repeat", {}, template);
}
