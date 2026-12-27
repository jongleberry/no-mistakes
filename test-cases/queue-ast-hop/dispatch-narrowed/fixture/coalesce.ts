import { Queue, Worker } from "bullmq";
import { EMAIL, TEXT } from "./names";
import other from "external-processor";
import email from "./email";
const localemail = async (job) => {
  if (job.name !== EMAIL) return;
  return send(job.data);
};
import text from "./text";
const localtext = async (job) => {
  if (job.name === TEXT) return send(job.data);
};
import all from "./all";
const localall = async (job) => wrap(job.data);
{
  const q = new Queue("ii-coalesce-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "ii-coalesce-filtered",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ??
      (async (job) => {
        if (job.name === TEXT) return send(job.data);
      }),
  );
}
{
  const q = new Queue("ii-coalesce-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-coalesce-all",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ?? (async (job) => wrap(job.data)),
  );
}
{
  const q = new Queue("ii-coalesce-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-coalesce-unknown",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ?? unresolved,
  );
}
{
  const q = new Queue("ii-coalesce-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-coalesce-absent",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ?? undefined,
  );
}
{
  const q = new Queue("ll-coalesce-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("ll-coalesce-filtered", localemail ?? localtext);
}
{
  const q = new Queue("ll-coalesce-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("ll-coalesce-all", localemail ?? localall);
}
{
  const q = new Queue("mm-coalesce-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("mm-coalesce-filtered", email ?? text);
}
{
  const q = new Queue("mm-coalesce-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mm-coalesce-all", email ?? all);
}
{
  const q = new Queue("mm-coalesce-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mm-coalesce-unknown", email ?? other);
}
{
  const q = new Queue("il-coalesce-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "il-coalesce-filtered",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ?? localtext,
  );
}
{
  const q = new Queue("il-coalesce-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "il-coalesce-all",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ?? localall,
  );
}
{
  const q = new Queue("im-coalesce-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "im-coalesce-filtered",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ?? text,
  );
}
{
  const q = new Queue("im-coalesce-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "im-coalesce-all",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ?? all,
  );
}
{
  const q = new Queue("im-coalesce-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "im-coalesce-unknown",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ?? other,
  );
}
{
  const q = new Queue("lm-coalesce-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("lm-coalesce-filtered", localemail ?? text);
}
{
  const q = new Queue("lm-coalesce-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("lm-coalesce-all", localemail ?? all);
}
{
  const q = new Queue("lm-coalesce-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("lm-coalesce-unknown", localemail ?? other);
}
{
  const q = new Queue("li-coalesce-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "li-coalesce-filtered",
    localemail ??
      (async (job) => {
        if (job.name === TEXT) return send(job.data);
      }),
  );
}
{
  const q = new Queue("li-coalesce-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-coalesce-all", localemail ?? (async (job) => wrap(job.data)));
}
{
  const q = new Queue("li-coalesce-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-coalesce-unknown", localemail ?? unresolved);
}
{
  const q = new Queue("li-coalesce-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-coalesce-absent", localemail ?? undefined);
}
{
  const q = new Queue("mi-coalesce-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "mi-coalesce-filtered",
    email ??
      (async (job) => {
        if (job.name === TEXT) return send(job.data);
      }),
  );
}
{
  const q = new Queue("mi-coalesce-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-coalesce-all", email ?? (async (job) => wrap(job.data)));
}
{
  const q = new Queue("mi-coalesce-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-coalesce-unknown", email ?? unresolved);
}
{
  const q = new Queue("mi-coalesce-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-coalesce-absent", email ?? undefined);
}
{
  const q = new Queue("ml-coalesce-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("ml-coalesce-filtered", email ?? localtext);
}
{
  const q = new Queue("ml-coalesce-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("ml-coalesce-all", email ?? localall);
}
