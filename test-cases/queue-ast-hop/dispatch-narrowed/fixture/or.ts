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
  const q = new Queue("ii-or-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "ii-or-filtered",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) ||
      (async (job) => {
        if (job.name === TEXT) return send(job.data);
      }),
  );
}
{
  const q = new Queue("ii-or-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-or-all",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) || (async (job) => wrap(job.data)),
  );
}
{
  const q = new Queue("ii-or-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-or-unknown",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) || unresolved,
  );
}
{
  const q = new Queue("ii-or-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-or-absent",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) || undefined,
  );
}
{
  const q = new Queue("ll-or-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("ll-or-filtered", localemail || localtext);
}
{
  const q = new Queue("ll-or-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("ll-or-all", localemail || localall);
}
{
  const q = new Queue("mm-or-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("mm-or-filtered", email || text);
}
{
  const q = new Queue("mm-or-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mm-or-all", email || all);
}
{
  const q = new Queue("mm-or-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mm-or-unknown", email || other);
}
{
  const q = new Queue("il-or-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "il-or-filtered",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) || localtext,
  );
}
{
  const q = new Queue("il-or-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "il-or-all",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) || localall,
  );
}
{
  const q = new Queue("im-or-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "im-or-filtered",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) || text,
  );
}
{
  const q = new Queue("im-or-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "im-or-all",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) || all,
  );
}
{
  const q = new Queue("im-or-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "im-or-unknown",
    (async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    }) || other,
  );
}
{
  const q = new Queue("lm-or-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("lm-or-filtered", localemail || text);
}
{
  const q = new Queue("lm-or-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("lm-or-all", localemail || all);
}
{
  const q = new Queue("lm-or-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("lm-or-unknown", localemail || other);
}
{
  const q = new Queue("li-or-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "li-or-filtered",
    localemail ||
      (async (job) => {
        if (job.name === TEXT) return send(job.data);
      }),
  );
}
{
  const q = new Queue("li-or-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-or-all", localemail || (async (job) => wrap(job.data)));
}
{
  const q = new Queue("li-or-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-or-unknown", localemail || unresolved);
}
{
  const q = new Queue("li-or-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-or-absent", localemail || undefined);
}
{
  const q = new Queue("mi-or-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "mi-or-filtered",
    email ||
      (async (job) => {
        if (job.name === TEXT) return send(job.data);
      }),
  );
}
{
  const q = new Queue("mi-or-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-or-all", email || (async (job) => wrap(job.data)));
}
{
  const q = new Queue("mi-or-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-or-unknown", email || unresolved);
}
{
  const q = new Queue("mi-or-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-or-absent", email || undefined);
}
{
  const q = new Queue("ml-or-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("ml-or-filtered", email || localtext);
}
{
  const q = new Queue("ml-or-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("ml-or-all", email || localall);
}
