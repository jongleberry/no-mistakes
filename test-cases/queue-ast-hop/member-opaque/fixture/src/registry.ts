import { Queue, Worker } from "glide-mq";
import { secondary as imported } from "./source";
const mailQueue = new Queue("mail", {});
export const queues = { mail: mailQueue };
export const jobs = makeJobs();
export default makeJobs();
export const spread = { mail: new Queue("spread", {}), ...extra };
export const computed = { mail: new Queue("computed", {}), [key]: other };
export class Mixed {
  static q = imported;
  static unknown = makeQueue();
  static cache = new Set();
}
new Worker("mail", async (job) => {
  if (job.name === "send") return true;
});
spread.mail.add("local-spread", {});
spread[key].add("local-spread-key", {});
computed.mail.add("local-computed", {});
computed[key].add("local-computed-key", {});
Mixed.unknown.add("local-call", {});
jobs.q.add("local-jobs", {});
queues.mail.add("local-registry", {});
Mixed.cache.add("skip");
export * as library from "./source";
makeJobs().q.add("call-expression", {});
const Constructor = Mixed;
new Constructor().q.add("constructor-alias", {});
const alias = queues;
alias.mail.add("registry-alias", {});
const selected = flag ? queues : jobs;
selected.mail.add("conditional", {});
new Unknown().q.add("unknown-class", {});
