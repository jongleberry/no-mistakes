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
  const queue = new Queue("ii-nested-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-nested-all",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : next
        ? async (job) => wrap(job.data)
        : async (job) => {
            if (job.name === "send-email") return send(job.data);
          },
  );
}

{
  const queue = new Queue("ii-nested-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-nested-unknown",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : next
        ? other
        : async (job) => {
            if (job.name === "send-email") return send(job.data);
          },
  );
}

{
  const queue = new Queue("ii-nested-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "ii-nested-absent",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : next
        ? undefined
        : async (job) => {
            if (job.name === "send-email") return send(job.data);
          },
  );
}

{
  const queue = new Queue("ll-nested-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("ll-nested-filtered", flag ? email : next ? text : email);
}

{
  const queue = new Queue("ll-nested-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("ll-nested-all", flag ? email : next ? all : email);
}

{
  const queue = new Queue("mm-nested-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("mm-nested-filtered", flag ? importedEmail : next ? importedText : importedEmail);
}

{
  const queue = new Queue("mm-nested-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mm-nested-all", flag ? importedEmail : next ? importedAll : importedEmail);
}

{
  const queue = new Queue("mm-nested-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mm-nested-unknown", flag ? importedEmail : next ? unresolved : importedEmail);
}

{
  const queue = new Queue("il-nested-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "il-nested-filtered",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : next
        ? text
        : async (job) => {
            if (job.name === "send-email") return send(job.data);
          },
  );
}

{
  const queue = new Queue("il-nested-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "il-nested-all",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : next
        ? all
        : async (job) => {
            if (job.name === "send-email") return send(job.data);
          },
  );
}

{
  const queue = new Queue("im-nested-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "im-nested-filtered",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : next
        ? importedText
        : async (job) => {
            if (job.name === "send-email") return send(job.data);
          },
  );
}

{
  const queue = new Queue("im-nested-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "im-nested-all",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : next
        ? importedAll
        : async (job) => {
            if (job.name === "send-email") return send(job.data);
          },
  );
}

{
  const queue = new Queue("im-nested-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "im-nested-unknown",
    flag
      ? async (job) => {
          if (job.name === "send-email") return send(job.data);
        }
      : next
        ? unresolved
        : async (job) => {
            if (job.name === "send-email") return send(job.data);
          },
  );
}

{
  const queue = new Queue("lm-nested-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("lm-nested-filtered", flag ? email : next ? importedText : email);
}

{
  const queue = new Queue("lm-nested-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("lm-nested-all", flag ? email : next ? importedAll : email);
}

{
  const queue = new Queue("lm-nested-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("lm-nested-unknown", flag ? email : next ? unresolved : email);
}

{
  const queue = new Queue("li-nested-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "li-nested-filtered",
    flag
      ? email
      : next
        ? async (job) => {
            if (job.name === "send-text") return send(job.data);
          }
        : email,
  );
}

{
  const queue = new Queue("li-nested-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-nested-all", flag ? email : next ? async (job) => wrap(job.data) : email);
}

{
  const queue = new Queue("li-nested-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-nested-unknown", flag ? email : next ? other : email);
}

{
  const queue = new Queue("li-nested-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("li-nested-absent", flag ? email : next ? undefined : email);
}

{
  const queue = new Queue("mi-nested-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker(
    "mi-nested-filtered",
    flag
      ? importedEmail
      : next
        ? async (job) => {
            if (job.name === "send-text") return send(job.data);
          }
        : importedEmail,
  );
}

{
  const queue = new Queue("mi-nested-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker(
    "mi-nested-all",
    flag ? importedEmail : next ? async (job) => wrap(job.data) : importedEmail,
  );
}

{
  const queue = new Queue("mi-nested-unknown");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-nested-unknown", flag ? importedEmail : next ? other : importedEmail);
}

{
  const queue = new Queue("mi-nested-absent");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("mi-nested-absent", flag ? importedEmail : next ? undefined : importedEmail);
}

{
  const queue = new Queue("ml-nested-filtered");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  queue.add("send-text", {});
  new Worker("ml-nested-filtered", flag ? importedEmail : next ? text : importedEmail);
}

{
  const queue = new Queue("ml-nested-all");
  queue.add("send-email", {});
  queue.add("send-invoice", {});
  new Worker("ml-nested-all", flag ? importedEmail : next ? all : importedEmail);
}
