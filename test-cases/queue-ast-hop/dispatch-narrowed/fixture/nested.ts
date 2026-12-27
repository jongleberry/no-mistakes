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
  const q = new Queue("ii-nested-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "ii-nested-filtered",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : next
        ? async (job) => {
            if (job.name === TEXT) return send(job.data);
          }
        : async (job) => {
            if (job.name !== EMAIL) return;
            return send(job.data);
          },
  );
}
{
  const q = new Queue("ii-nested-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-nested-all",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : next
        ? async (job) => wrap(job.data)
        : async (job) => {
            if (job.name !== EMAIL) return;
            return send(job.data);
          },
  );
}
{
  const q = new Queue("ii-nested-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-nested-unknown",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : next
        ? unresolved
        : async (job) => {
            if (job.name !== EMAIL) return;
            return send(job.data);
          },
  );
}
{
  const q = new Queue("ii-nested-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "ii-nested-absent",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : next
        ? undefined
        : async (job) => {
            if (job.name !== EMAIL) return;
            return send(job.data);
          },
  );
}
{
  const q = new Queue("ll-nested-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("ll-nested-filtered", flag ? localemail : next ? localtext : localemail);
}
{
  const q = new Queue("ll-nested-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("ll-nested-all", flag ? localemail : next ? localall : localemail);
}
{
  const q = new Queue("mm-nested-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("mm-nested-filtered", flag ? email : next ? text : email);
}
{
  const q = new Queue("mm-nested-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mm-nested-all", flag ? email : next ? all : email);
}
{
  const q = new Queue("mm-nested-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mm-nested-unknown", flag ? email : next ? other : email);
}
{
  const q = new Queue("il-nested-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "il-nested-filtered",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : next
        ? localtext
        : async (job) => {
            if (job.name !== EMAIL) return;
            return send(job.data);
          },
  );
}
{
  const q = new Queue("il-nested-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "il-nested-all",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : next
        ? localall
        : async (job) => {
            if (job.name !== EMAIL) return;
            return send(job.data);
          },
  );
}
{
  const q = new Queue("im-nested-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "im-nested-filtered",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : next
        ? text
        : async (job) => {
            if (job.name !== EMAIL) return;
            return send(job.data);
          },
  );
}
{
  const q = new Queue("im-nested-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "im-nested-all",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : next
        ? all
        : async (job) => {
            if (job.name !== EMAIL) return;
            return send(job.data);
          },
  );
}
{
  const q = new Queue("im-nested-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "im-nested-unknown",
    flag
      ? async (job) => {
          if (job.name !== EMAIL) return;
          return send(job.data);
        }
      : next
        ? other
        : async (job) => {
            if (job.name !== EMAIL) return;
            return send(job.data);
          },
  );
}
{
  const q = new Queue("lm-nested-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("lm-nested-filtered", flag ? localemail : next ? text : localemail);
}
{
  const q = new Queue("lm-nested-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("lm-nested-all", flag ? localemail : next ? all : localemail);
}
{
  const q = new Queue("lm-nested-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("lm-nested-unknown", flag ? localemail : next ? other : localemail);
}
{
  const q = new Queue("li-nested-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "li-nested-filtered",
    flag
      ? localemail
      : next
        ? async (job) => {
            if (job.name === TEXT) return send(job.data);
          }
        : localemail,
  );
}
{
  const q = new Queue("li-nested-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker(
    "li-nested-all",
    flag ? localemail : next ? async (job) => wrap(job.data) : localemail,
  );
}
{
  const q = new Queue("li-nested-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-nested-unknown", flag ? localemail : next ? unresolved : localemail);
}
{
  const q = new Queue("li-nested-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("li-nested-absent", flag ? localemail : next ? undefined : localemail);
}
{
  const q = new Queue("mi-nested-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker(
    "mi-nested-filtered",
    flag
      ? email
      : next
        ? async (job) => {
            if (job.name === TEXT) return send(job.data);
          }
        : email,
  );
}
{
  const q = new Queue("mi-nested-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-nested-all", flag ? email : next ? async (job) => wrap(job.data) : email);
}
{
  const q = new Queue("mi-nested-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-nested-unknown", flag ? email : next ? unresolved : email);
}
{
  const q = new Queue("mi-nested-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("mi-nested-absent", flag ? email : next ? undefined : email);
}
{
  const q = new Queue("ml-nested-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  new Worker("ml-nested-filtered", flag ? email : next ? localtext : email);
}
{
  const q = new Queue("ml-nested-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  new Worker("ml-nested-all", flag ? email : next ? localall : email);
}
