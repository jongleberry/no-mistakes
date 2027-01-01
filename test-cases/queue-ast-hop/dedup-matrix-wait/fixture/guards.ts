import { Queue, Worker } from "glide-mq";
import { OTHER, TX_IF, TX_CASE, PACK, SEND } from "./names";
export const queue = new Queue("orders");
const LOCAL = "pack";



new Worker("orders", async job => {
  if (job.name !== OTHER) {
    await queue.addAndWait(PACK, {}, { jobId: job.id });
    await queue.addAndWait(SEND, {}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  await tx(async () => {
    if (job.name === TX_IF) {
      await queue.addAndWait(PACK, {}, { jobId: job.id });
      await queue.addAndWait(SEND, {}, { jobId: job.id });
    }
  });
});

new Worker("orders", async job => {
  await tx(async () => {
    switch (job.name) {
      case TX_CASE:
        await queue.addAndWait(PACK, {}, { jobId: job.id });
        await queue.addAndWait(SEND, {}, { jobId: job.id });
    }
  });
});

new Worker("orders", async job => {
  if (job.name !== PACK) return;
  await queue.addAndWait(PACK, {}, { jobId: job.id });
  await queue.addAndWait(SEND, {}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name === PACK) return;
  await queue.addAndWait(PACK, {}, { jobId: job.id });
  await queue.addAndWait(SEND, {}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name !== "pack") throw new Error();
  await queue.addAndWait(PACK, {}, { jobId: job.id });
  await queue.addAndWait(SEND, {}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name === "pack") throw new Error();
  await queue.addAndWait(PACK, {}, { jobId: job.id });
  await queue.addAndWait(SEND, {}, { jobId: job.id });
});

new Worker("orders", async job => {
  for (const item of job.data) {
    if (job.name !== LOCAL) continue;
    await queue.addAndWait(PACK, {}, { jobId: job.id });
    await queue.addAndWait(SEND, {}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  for (const item of job.data) {
    if (job.name === LOCAL) continue;
    await queue.addAndWait(PACK, {}, { jobId: job.id });
    await queue.addAndWait(SEND, {}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  switch (job.name) {
    case "pack":
      if (job.name === "pack") break;
    case "send":
      await queue.addAndWait(PACK, {}, { jobId: job.id });
      await queue.addAndWait(SEND, {}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  switch (job.name) {
    default:
      if (job.name !== PACK) break;
      await queue.addAndWait(PACK, {}, { jobId: job.id });
      await queue.addAndWait(SEND, {}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  if (job.name !== PACK) {
    if (job.data.skip) return;
  }
  await queue.addAndWait(PACK, {}, { jobId: job.id });
  await queue.addAndWait(SEND, {}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.data.skip) {
    if (job.name !== LOCAL) return;
    await queue.addAndWait(PACK, {}, { jobId: job.id });
    await queue.addAndWait(SEND, {}, { jobId: job.id });
  }
  await queue.addAndWait(PACK, {}, { jobId: job.id });
  await queue.addAndWait(SEND, {}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name === LOCAL) {
    if (job.data.skip) throw new Error();
    else return;
  }
  await queue.addAndWait(PACK, {}, { jobId: job.id });
  await queue.addAndWait(SEND, {}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name === PACK) {
    log(job);
  } else {
    return;
  }
  await queue.addAndWait(PACK, {}, { jobId: job.id });
  await queue.addAndWait(SEND, {}, { jobId: job.id });
});

new Worker("orders", async job => {
  switch (job.name) {
    case "pack":
      if (job.name !== "pack") break;
    case "send":
      await queue.addAndWait(PACK, {}, { jobId: job.id });
      await queue.addAndWait(SEND, {}, { jobId: job.id });
  }
});
