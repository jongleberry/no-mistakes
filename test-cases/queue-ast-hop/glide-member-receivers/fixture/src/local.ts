import { Queue, Worker } from "glide-mq";

const queues = { mail: new Queue("mail", {}) };
queues.mail.add("letter", {});
new Worker("mail", async () => {});

class Jobs {
  static q = new Queue("static", {});
  q = new Queue("instance", {});
  static send() { Jobs.q.add("static-send", {}); }
}
const jobs = new Jobs();
jobs.q.add("instance-send", {});
new Worker(jobs.q.name, async () => {});
new Worker(Jobs.q.name, async () => {});

class Other { q = new Set(); }
const other = new Other();
other.q.add("ignore");
let replaced = new Jobs();
replaced = new Jobs();
replaced.q.add("ignore", {});
const changed = new Jobs();
changed.q = new Queue("replacement", {});
changed.q.add("ignore", {});
function updateOther(jobs: Other) {
  jobs.q = new Set();
}
