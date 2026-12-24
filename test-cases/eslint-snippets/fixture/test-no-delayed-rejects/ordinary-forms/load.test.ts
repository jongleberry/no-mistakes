import { expect, it } from "vitest";
import { load, prepare } from "./load";

it("passes an arrow function", async () => {
  const run = async () => load();
  await prepare();
  await expect(run).rejects.toThrow("missing");
});

it("passes a function expression", async () => {
  const run = async function () {
    await load();
  };
  await prepare();
  await expect(run).rejects.toThrow("missing");
});

it("calls the function in the assertion", async () => {
  const run = () => load();
  await prepare();
  await expect(run()).rejects.toThrow("missing");
});

it("starts the promise before other work", async () => {
  const pending = load();
  await prepare();
  await expect(pending).rejects.toThrow("missing"); // report
});

it("starts the promise in a function called at once", async () => {
  const pending = (async () => load())();
  await prepare();
  await expect(pending).rejects.toThrow("missing"); // report
});
