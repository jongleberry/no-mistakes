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
  const q = new Queue("ii-separate-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  if (flag) {
    new Worker("ii-separate-filtered", async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    });
  } else {
    new Worker("ii-separate-filtered", async (job) => {
      if (job.name === TEXT) return send(job.data);
    });
  }
}
{
  const q = new Queue("ii-separate-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("ii-separate-all", async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    });
  } else {
    new Worker("ii-separate-all", async (job) => wrap(job.data));
  }
}
{
  const q = new Queue("ii-separate-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("ii-separate-unknown", async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    });
  } else {
    new Worker("ii-separate-unknown", unresolved);
  }
}
{
  const q = new Queue("ii-separate-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("ii-separate-absent", async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    });
  }
}
{
  const q = new Queue("ll-separate-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  if (flag) {
    new Worker("ll-separate-filtered", localemail);
  } else {
    new Worker("ll-separate-filtered", localtext);
  }
}
{
  const q = new Queue("ll-separate-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("ll-separate-all", localemail);
  } else {
    new Worker("ll-separate-all", localall);
  }
}
{
  const q = new Queue("mm-separate-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  if (flag) {
    new Worker("mm-separate-filtered", email);
  } else {
    new Worker("mm-separate-filtered", text);
  }
}
{
  const q = new Queue("mm-separate-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("mm-separate-all", email);
  } else {
    new Worker("mm-separate-all", all);
  }
}
{
  const q = new Queue("mm-separate-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("mm-separate-unknown", email);
  } else {
    new Worker("mm-separate-unknown", other);
  }
}
{
  const q = new Queue("il-separate-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  if (flag) {
    new Worker("il-separate-filtered", async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    });
  } else {
    new Worker("il-separate-filtered", localtext);
  }
}
{
  const q = new Queue("il-separate-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("il-separate-all", async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    });
  } else {
    new Worker("il-separate-all", localall);
  }
}
{
  const q = new Queue("im-separate-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  if (flag) {
    new Worker("im-separate-filtered", async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    });
  } else {
    new Worker("im-separate-filtered", text);
  }
}
{
  const q = new Queue("im-separate-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("im-separate-all", async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    });
  } else {
    new Worker("im-separate-all", all);
  }
}
{
  const q = new Queue("im-separate-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("im-separate-unknown", async (job) => {
      if (job.name !== EMAIL) return;
      return send(job.data);
    });
  } else {
    new Worker("im-separate-unknown", other);
  }
}
{
  const q = new Queue("lm-separate-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  if (flag) {
    new Worker("lm-separate-filtered", localemail);
  } else {
    new Worker("lm-separate-filtered", text);
  }
}
{
  const q = new Queue("lm-separate-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("lm-separate-all", localemail);
  } else {
    new Worker("lm-separate-all", all);
  }
}
{
  const q = new Queue("lm-separate-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("lm-separate-unknown", localemail);
  } else {
    new Worker("lm-separate-unknown", other);
  }
}
{
  const q = new Queue("li-separate-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  if (flag) {
    new Worker("li-separate-filtered", localemail);
  } else {
    new Worker("li-separate-filtered", async (job) => {
      if (job.name === TEXT) return send(job.data);
    });
  }
}
{
  const q = new Queue("li-separate-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("li-separate-all", localemail);
  } else {
    new Worker("li-separate-all", async (job) => wrap(job.data));
  }
}
{
  const q = new Queue("li-separate-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("li-separate-unknown", localemail);
  } else {
    new Worker("li-separate-unknown", unresolved);
  }
}
{
  const q = new Queue("li-separate-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("li-separate-absent", localemail);
  }
}
{
  const q = new Queue("mi-separate-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  if (flag) {
    new Worker("mi-separate-filtered", email);
  } else {
    new Worker("mi-separate-filtered", async (job) => {
      if (job.name === TEXT) return send(job.data);
    });
  }
}
{
  const q = new Queue("mi-separate-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("mi-separate-all", email);
  } else {
    new Worker("mi-separate-all", async (job) => wrap(job.data));
  }
}
{
  const q = new Queue("mi-separate-unknown");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("mi-separate-unknown", email);
  } else {
    new Worker("mi-separate-unknown", unresolved);
  }
}
{
  const q = new Queue("mi-separate-absent");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("mi-separate-absent", email);
  }
}
{
  const q = new Queue("ml-separate-filtered");
  q.add("send-email", {});
  q.add("send-invoice", {});
  q.add("send-text", {});
  if (flag) {
    new Worker("ml-separate-filtered", email);
  } else {
    new Worker("ml-separate-filtered", localtext);
  }
}
{
  const q = new Queue("ml-separate-all");
  q.add("send-email", {});
  q.add("send-invoice", {});
  if (flag) {
    new Worker("ml-separate-all", email);
  } else {
    new Worker("ml-separate-all", localall);
  }
}
