import { Queue, Worker } from "glide-mq";
import { OTHER, TX_IF, TX_CASE, PACK, SEND, makeEnqueue } from "./names";
export const queue = new Queue("orders");
const LOCAL = "pack";
const pack = makeEnqueue({ name: PACK });
const send = makeEnqueue({ name: SEND });

new Worker("orders", async job => {
  if (job.name !== OTHER) {
    await pack({}, { jobId: job.id });
    await send({}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  await tx(async () => {
    if (job.name === TX_IF) {
      await pack({}, { jobId: job.id });
      await send({}, { jobId: job.id });
    }
  });
});

new Worker("orders", async job => {
  await tx(async () => {
    switch (job.name) {
      case TX_CASE:
        await pack({}, { jobId: job.id });
        await send({}, { jobId: job.id });
    }
  });
});

new Worker("orders", async job => {
  if (job.name !== PACK) return;
  await pack({}, { jobId: job.id });
  await send({}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name === PACK) return;
  await pack({}, { jobId: job.id });
  await send({}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name !== "pack") throw new Error();
  await pack({}, { jobId: job.id });
  await send({}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name === "pack") throw new Error();
  await pack({}, { jobId: job.id });
  await send({}, { jobId: job.id });
});

new Worker("orders", async job => {
  for (const item of job.data) {
    if (job.name !== LOCAL) continue;
    await pack({}, { jobId: job.id });
    await send({}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  for (const item of job.data) {
    if (job.name === LOCAL) continue;
    await pack({}, { jobId: job.id });
    await send({}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  switch (job.name) {
    case "pack":
      if (job.name === "pack") break;
    case "send":
      await pack({}, { jobId: job.id });
      await send({}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  switch (job.name) {
    default:
      if (job.name !== PACK) break;
      await pack({}, { jobId: job.id });
      await send({}, { jobId: job.id });
  }
});

new Worker("orders", async job => {
  if (job.name !== PACK) {
    if (job.data.skip) return;
  }
  await pack({}, { jobId: job.id });
  await send({}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.data.skip) {
    if (job.name !== LOCAL) return;
    await pack({}, { jobId: job.id });
    await send({}, { jobId: job.id });
  }
  await pack({}, { jobId: job.id });
  await send({}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name === LOCAL) {
    if (job.data.skip) throw new Error();
    else return;
  }
  await pack({}, { jobId: job.id });
  await send({}, { jobId: job.id });
});

new Worker("orders", async job => {
  if (job.name === PACK) {
    log(job);
  } else {
    return;
  }
  await pack({}, { jobId: job.id });
  await send({}, { jobId: job.id });
});

new Worker("orders", async job => {
  switch (job.name) {
    case "pack":
      if (job.name !== "pack") break;
    case "send":
      await pack({}, { jobId: job.id });
      await send({}, { jobId: job.id });
  }
});
