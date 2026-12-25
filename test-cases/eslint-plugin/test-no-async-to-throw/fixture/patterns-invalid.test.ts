import { expect, it } from "vitest";
import { enqueueJob } from "./jobs";
import { enqueueEmail as send } from "../../server/jobs";
import enqueueDefault from "@app/queues/mail";
import * as jobs from "./jobs";
import { render } from "tile-kit";

const alias = enqueueJob;
const { enqueueSms } = require("./jobs");

it("asserts synchronously", () => {
  expect(() => enqueueJob()).not.toThrow();
  expect(() => send()).toThrow();
  expect(enqueueDefault).not.toThrow();
  expect(() => jobs.enqueueJob()).not.toThrow();
  expect(() => alias()).not.toThrow();
  expect(() => render()).not.toThrow();
  expect(() => enqueueSms()).not.toThrow();
});
