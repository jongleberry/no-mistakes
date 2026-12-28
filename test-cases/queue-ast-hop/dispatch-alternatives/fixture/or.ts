import { Queue, Worker } from "bullmq";
import importedEmail from "./email";
import importedText from "./text";
import importedAll from "./all";
import unresolved from "external-processor";
const email = async (job) => {
  if (job.name === "send-email") return send(job.data);
};
const text = async (job) => {
  if (job.name === "send-text") return send(job.data);
};
const all = async (job) => wrap(job.data);

{
  const queue = new Queue("ii-or-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-or-all",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) || (async (job) => wrap(job.data)),
  );
}

{
  const queue = new Queue("ii-or-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-or-unknown",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) || other,
  );
}

{
  const queue = new Queue("ii-or-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-or-absent",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) || undefined,
  );
}

{
  const queue = new Queue("ll-or-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("ll-or-filtered", email || text);
}

{
  const queue = new Queue("ll-or-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("ll-or-all", email || all);
}

{
  const queue = new Queue("mm-or-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("mm-or-filtered", importedEmail || importedText);
}

{
  const queue = new Queue("mm-or-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mm-or-all", importedEmail || importedAll);
}

{
  const queue = new Queue("mm-or-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mm-or-unknown", importedEmail || unresolved);
}

{
  const queue = new Queue("il-or-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "il-or-filtered",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) || text,
  );
}

{
  const queue = new Queue("il-or-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "il-or-all",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) || all,
  );
}

{
  const queue = new Queue("im-or-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "im-or-filtered",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) || importedText,
  );
}

{
  const queue = new Queue("im-or-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "im-or-all",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) || importedAll,
  );
}

{
  const queue = new Queue("im-or-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "im-or-unknown",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) || unresolved,
  );
}

{
  const queue = new Queue("lm-or-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("lm-or-filtered", email || importedText);
}

{
  const queue = new Queue("lm-or-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("lm-or-all", email || importedAll);
}

{
  const queue = new Queue("lm-or-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("lm-or-unknown", email || unresolved);
}

{
  const queue = new Queue("li-or-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "li-or-filtered",
    email ||
      (async (job) => {
        if (job.name === "send-text") return send(job.data);
      }),
  );
}

{
  const queue = new Queue("li-or-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-or-all", email || (async (job) => wrap(job.data)));
}

{
  const queue = new Queue("li-or-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-or-unknown", email || other);
}

{
  const queue = new Queue("li-or-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-or-absent", email || undefined);
}

{
  const queue = new Queue("mi-or-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "mi-or-filtered",
    importedEmail ||
      (async (job) => {
        if (job.name === "send-text") return send(job.data);
      }),
  );
}

{
  const queue = new Queue("mi-or-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-or-all", importedEmail || (async (job) => wrap(job.data)));
}

{
  const queue = new Queue("mi-or-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-or-unknown", importedEmail || other);
}

{
  const queue = new Queue("mi-or-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-or-absent", importedEmail || undefined);
}

{
  const queue = new Queue("ml-or-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("ml-or-filtered", importedEmail || text);
}

{
  const queue = new Queue("ml-or-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("ml-or-all", importedEmail || all);
}
