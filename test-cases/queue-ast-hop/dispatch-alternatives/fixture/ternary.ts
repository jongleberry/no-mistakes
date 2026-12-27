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
  const queue = new Queue("ii-ternary-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-ternary-all",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : async (job) => wrap(job.data),
  );
}

{
  const queue = new Queue("ii-ternary-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-ternary-unknown",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : other,
  );
}

{
  const queue = new Queue("ii-ternary-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-ternary-absent",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : undefined,
  );
}

{
  const queue = new Queue("ll-ternary-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("ll-ternary-filtered", flag ? email : text);
}

{
  const queue = new Queue("ll-ternary-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("ll-ternary-all", flag ? email : all);
}

{
  const queue = new Queue("mm-ternary-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("mm-ternary-filtered", flag ? importedEmail : importedText);
}

{
  const queue = new Queue("mm-ternary-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mm-ternary-all", flag ? importedEmail : importedAll);
}

{
  const queue = new Queue("mm-ternary-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mm-ternary-unknown", flag ? importedEmail : unresolved);
}

{
  const queue = new Queue("il-ternary-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "il-ternary-filtered",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : text,
  );
}

{
  const queue = new Queue("il-ternary-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "il-ternary-all",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : all,
  );
}

{
  const queue = new Queue("im-ternary-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "im-ternary-filtered",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : importedText,
  );
}

{
  const queue = new Queue("im-ternary-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "im-ternary-all",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : importedAll,
  );
}

{
  const queue = new Queue("im-ternary-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "im-ternary-unknown",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : unresolved,
  );
}

{
  const queue = new Queue("lm-ternary-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("lm-ternary-filtered", flag ? email : importedText);
}

{
  const queue = new Queue("lm-ternary-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("lm-ternary-all", flag ? email : importedAll);
}

{
  const queue = new Queue("lm-ternary-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("lm-ternary-unknown", flag ? email : unresolved);
}

{
  const queue = new Queue("li-ternary-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "li-ternary-filtered",
    flag
      ? email
      : async (job) => {
          if (job.name === "send-text") return send(job.data);
        },
  );
}

{
  const queue = new Queue("li-ternary-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-ternary-all", flag ? email : async (job) => wrap(job.data));
}

{
  const queue = new Queue("li-ternary-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-ternary-unknown", flag ? email : other);
}

{
  const queue = new Queue("li-ternary-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-ternary-absent", flag ? email : undefined);
}

{
  const queue = new Queue("mi-ternary-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "mi-ternary-filtered",
    flag
      ? importedEmail
      : async (job) => {
          if (job.name === "send-text") return send(job.data);
        },
  );
}

{
  const queue = new Queue("mi-ternary-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-ternary-all", flag ? importedEmail : async (job) => wrap(job.data));
}

{
  const queue = new Queue("mi-ternary-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-ternary-unknown", flag ? importedEmail : other);
}

{
  const queue = new Queue("mi-ternary-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-ternary-absent", flag ? importedEmail : undefined);
}

{
  const queue = new Queue("ml-ternary-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("ml-ternary-filtered", flag ? importedEmail : text);
}

{
  const queue = new Queue("ml-ternary-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("ml-ternary-all", flag ? importedEmail : all);
}
