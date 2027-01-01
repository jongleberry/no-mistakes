import { Queue, Worker } from "glide-mq";
import { IMPORTED, enqueue } from "./names";
export const queue = new Queue("orders");

const NAME = "pack";
enum Jobs { PACK = "pack", SEND = "send" }
const Types = { PACK: "pack", SEND: "send" } as const;
let changed = "send";
changed = "pack";
new Worker("orders", async job => {
  switch (job.name) { case "pack": await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case `pack`: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case NAME: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case IMPORTED: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case Jobs.PACK: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case Jobs.SEND: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case Types.PACK: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case Types.SEND: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case changed: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case choose(): await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case dynamic.PACK: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case dynamic.PACK: break; default: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) {
    case "send":
      switch (job.name) { default: await enqueue(queue, "pack", { jobId: job.id }); }
      switch (job.name) { case choose(): await enqueue(queue, "pack", { jobId: job.id }); }
      break;
    case "pack":
      switch (job.name) { case "send": await enqueue(queue, "pack", { jobId: job.id }); }
      switch (job.name) { default: await enqueue(queue, "pack", { jobId: job.id }); }
      switch (job.data.kind) { case "send": await enqueue(queue, "pack", { jobId: job.id }); }
  }
  switch (job.name) {
    case choose():
      switch (job.name) { case "send": await enqueue(queue, "pack", { jobId: job.id }); }
      switch (job.name) { case "pack": await enqueue(queue, "pack", { jobId: job.id }); }
  }
  if (job.name === "send") {
    switch (job.name) { case "pack": await enqueue(queue, "pack", { jobId: job.id }); }
  } else {
    switch (job.name) { case "pack": await enqueue(queue, "pack", { jobId: job.id }); }
  }
  if (job.name !== "pack") {
    switch (job.name) { default: await enqueue(queue, "pack", { jobId: job.id }); }
  }
  switch (job.name) { case IMPORTED: case "send": await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { default: await enqueue(queue, "pack", { jobId: job.id }); break;
    case "send": await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case "send": break; default: await enqueue(queue, "pack", { jobId: job.id }); break;
    case IMPORTED: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case IMPORTED: default: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case IMPORTED: break; default: await enqueue(queue, "pack", { jobId: job.id }); }
  switch (job.name) { case "send": switch (job.data.kind) { default: await enqueue(queue, "pack", { jobId: job.id }); } }
});
