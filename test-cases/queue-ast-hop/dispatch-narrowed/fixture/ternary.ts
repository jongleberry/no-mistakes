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
  const q = new Queue("ii-ternary-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "ii-ternary-filtered",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : async (job) => {
          if (job.name === TEXT) return send(job.data);
        },
  );
}
{
  const q = new Queue("ii-ternary-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-ternary-all",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : async (job) => wrap(job.data),
  );
}
{
  const q = new Queue("ii-ternary-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-ternary-unknown",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : unresolved,
  );
}
{
  const q = new Queue("ii-ternary-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-ternary-absent",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : undefined,
  );
}
{
  const q = new Queue("ll-ternary-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("ll-ternary-filtered", flag ? localemail : localtext);
}
{
  const q = new Queue("ll-ternary-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("ll-ternary-all", flag ? localemail : localall);
}
{
  const q = new Queue("mm-ternary-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("mm-ternary-filtered", flag ? email : text);
}
{
  const q = new Queue("mm-ternary-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mm-ternary-all", flag ? email : all);
}
{
  const q = new Queue("mm-ternary-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mm-ternary-unknown", flag ? email : other);
}
{
  const q = new Queue("il-ternary-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "il-ternary-filtered",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : localtext,
  );
}
{
  const q = new Queue("il-ternary-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "il-ternary-all",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : localall,
  );
}
{
  const q = new Queue("im-ternary-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "im-ternary-filtered",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : text,
  );
}
{
  const q = new Queue("im-ternary-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "im-ternary-all",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : all,
  );
}
{
  const q = new Queue("im-ternary-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "im-ternary-unknown",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : other,
  );
}
{
  const q = new Queue("lm-ternary-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("lm-ternary-filtered", flag ? localemail : text);
}
{
  const q = new Queue("lm-ternary-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("lm-ternary-all", flag ? localemail : all);
}
{
  const q = new Queue("lm-ternary-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("lm-ternary-unknown", flag ? localemail : other);
}
{
  const q = new Queue("li-ternary-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "li-ternary-filtered",
    flag
      ? localemail
      : async (job) => {
          if (job.name === TEXT) return send(job.data);
        },
  );
}
{
  const q = new Queue("li-ternary-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-ternary-all", flag ? localemail : async (job) => wrap(job.data));
}
{
  const q = new Queue("li-ternary-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-ternary-unknown", flag ? localemail : unresolved);
}
{
  const q = new Queue("li-ternary-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-ternary-absent", flag ? localemail : undefined);
}
{
  const q = new Queue("mi-ternary-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "mi-ternary-filtered",
    flag
      ? email
      : async (job) => {
          if (job.name === TEXT) return send(job.data);
        },
  );
}
{
  const q = new Queue("mi-ternary-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-ternary-all", flag ? email : async (job) => wrap(job.data));
}
{
  const q = new Queue("mi-ternary-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-ternary-unknown", flag ? email : unresolved);
}
{
  const q = new Queue("mi-ternary-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-ternary-absent", flag ? email : undefined);
}
{
  const q = new Queue("ml-ternary-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("ml-ternary-filtered", flag ? email : localtext);
}
{
  const q = new Queue("ml-ternary-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("ml-ternary-all", flag ? email : localall);
}
