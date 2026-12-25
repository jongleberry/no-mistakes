import { expect, it } from "vitest";
import { enqueueJob, formatJob } from "./jobs";
import { enqueueJob as enqueueElsewhere } from "./jobs-sync";
import { enqueueLocal } from "@other/queues/mail";
import type { JobName } from "./jobs";
import { loadFactory } from "./factory";

function enqueueShadow() {}

let swapped = require("./jobs").enqueueJob;
swapped = enqueueShadow;

it("awaits rejections and leaves other calls alone", async (name: JobName) => {
  await expect(enqueueJob()).rejects.toThrow();
  expect(() => formatJob()).not.toThrow();
  expect(() => enqueueElsewhere()).not.toThrow();
  expect(() => enqueueLocal()).not.toThrow();
  expect(() => enqueueShadow()).not.toThrow();
  expect(() => swapped()).not.toThrow();
  expect(() => loadFactory().enqueueJob()).not.toThrow();
});
