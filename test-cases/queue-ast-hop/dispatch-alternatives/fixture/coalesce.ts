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
  const queue = new Queue("ii-coalesce-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-coalesce-all",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) ?? (async (job) => wrap(job.data)),
  );
}

{
  const queue = new Queue("ii-coalesce-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-coalesce-unknown",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) ?? other,
  );
}

{
  const queue = new Queue("ii-coalesce-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-coalesce-absent",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) ?? undefined,
  );
}

{
  const queue = new Queue("ll-coalesce-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("ll-coalesce-filtered", email ?? text);
}

{
  const queue = new Queue("ll-coalesce-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("ll-coalesce-all", email ?? all);
}

{
  const queue = new Queue("mm-coalesce-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("mm-coalesce-filtered", importedEmail ?? importedText);
}

{
  const queue = new Queue("mm-coalesce-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mm-coalesce-all", importedEmail ?? importedAll);
}

{
  const queue = new Queue("mm-coalesce-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mm-coalesce-unknown", importedEmail ?? unresolved);
}

{
  const queue = new Queue("il-coalesce-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "il-coalesce-filtered",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) ?? text,
  );
}

{
  const queue = new Queue("il-coalesce-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "il-coalesce-all",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) ?? all,
  );
}

{
  const queue = new Queue("im-coalesce-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "im-coalesce-filtered",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) ?? importedText,
  );
}

{
  const queue = new Queue("im-coalesce-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "im-coalesce-all",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) ?? importedAll,
  );
}

{
  const queue = new Queue("im-coalesce-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "im-coalesce-unknown",
    (async (job) => {
      if (job.name === "send-email") return send(job.data);
    }) ?? unresolved,
  );
}

{
  const queue = new Queue("lm-coalesce-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("lm-coalesce-filtered", email ?? importedText);
}

{
  const queue = new Queue("lm-coalesce-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("lm-coalesce-all", email ?? importedAll);
}

{
  const queue = new Queue("lm-coalesce-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("lm-coalesce-unknown", email ?? unresolved);
}

{
  const queue = new Queue("li-coalesce-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "li-coalesce-filtered",
    email ??
      (async (job) => {
        if (job.name === "send-text") return send(job.data);
      }),
  );
}

{
  const queue = new Queue("li-coalesce-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-coalesce-all", email ?? (async (job) => wrap(job.data)));
}

{
  const queue = new Queue("li-coalesce-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-coalesce-unknown", email ?? other);
}

{
  const queue = new Queue("li-coalesce-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-coalesce-absent", email ?? undefined);
}

{
  const queue = new Queue("mi-coalesce-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "mi-coalesce-filtered",
    importedEmail ??
      (async (job) => {
        if (job.name === "send-text") return send(job.data);
      }),
  );
}

{
  const queue = new Queue("mi-coalesce-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-coalesce-all", importedEmail ?? (async (job) => wrap(job.data)));
}

{
  const queue = new Queue("mi-coalesce-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-coalesce-unknown", importedEmail ?? other);
}

{
  const queue = new Queue("mi-coalesce-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-coalesce-absent", importedEmail ?? undefined);
}

{
  const queue = new Queue("ml-coalesce-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("ml-coalesce-filtered", importedEmail ?? text);
}

{
  const queue = new Queue("ml-coalesce-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("ml-coalesce-all", importedEmail ?? all);
}
