import { Queue, Worker } from "glide-mq";
import { IMPORTED } from "./names";
export const queue = new Queue("orders");

const NAME = "pack";
enum Jobs { PACK = "pack", SEND = "send" }
const Types = { PACK: "pack", SEND: "send" } as const;
let changed = "send";
changed = "pack";
new Worker("orders", async job => {
  switch (job.name) { case "pack": await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case `pack`: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case NAME: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case IMPORTED: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case Jobs.PACK: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case Jobs.SEND: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case Types.PACK: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case Types.SEND: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case changed: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case choose(): await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case dynamic.PACK: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case dynamic.PACK: break; default: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) {
    case "send":
      switch (job.name) { default: await queue.addAndWait("pack", {}, { jobId: job.id }); }
      switch (job.name) { case choose(): await queue.addAndWait("pack", {}, { jobId: job.id }); }
      break;
    case "pack":
      switch (job.name) { case "send": await queue.addAndWait("pack", {}, { jobId: job.id }); }
      switch (job.name) { default: await queue.addAndWait("pack", {}, { jobId: job.id }); }
      switch (job.data.kind) { case "send": await queue.addAndWait("pack", {}, { jobId: job.id }); }
  }
  switch (job.name) {
    case choose():
      switch (job.name) { case "send": await queue.addAndWait("pack", {}, { jobId: job.id }); }
      switch (job.name) { case "pack": await queue.addAndWait("pack", {}, { jobId: job.id }); }
  }
  if (job.name === "send") {
    switch (job.name) { case "pack": await queue.addAndWait("pack", {}, { jobId: job.id }); }
  } else {
    switch (job.name) { case "pack": await queue.addAndWait("pack", {}, { jobId: job.id }); }
  }
  if (job.name !== "pack") {
    switch (job.name) { default: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  }
  switch (job.name) { case IMPORTED: case "send": await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { default: await queue.addAndWait("pack", {}, { jobId: job.id }); break;
    case "send": await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case "send": break; default: await queue.addAndWait("pack", {}, { jobId: job.id }); break;
    case IMPORTED: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case IMPORTED: default: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case IMPORTED: break; default: await queue.addAndWait("pack", {}, { jobId: job.id }); }
  switch (job.name) { case "send": switch (job.data.kind) { default: await queue.addAndWait("pack", {}, { jobId: job.id }); } }
});
