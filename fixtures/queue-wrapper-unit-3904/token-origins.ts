import { createWorker, makeEnqueue } from "./wrappers";

createWorker("wrapper-unit", (job: { name: string; id?: string }) => {
  const send = makeEnqueue(
    { name: "aliased" },
    { attempts: 2, removeOnComplete: true, priority: 3 },
  );
  const token = job.id;
  [{ id: "child-1" }].forEach((job) => {
    send({}, { deduplication: job.id });
    const child = job.id;
    send({}, { deduplication: child });
    send({}, { deduplication: token });
  });
  [1].forEach(() => send({}, { deduplication: job.id }));
});

createWorker("wrapper-unit", function (job: { name: string; id?: string }) {
  const send = makeEnqueue(
    { name: "aliased" },
    { attempts: 2, removeOnComplete: true, priority: 3 },
  );
  Object.assign(job, { id: "replacement" });
  send({}, { deduplication: job.id });
});

createWorker("wrapper-unit", (job: { name: string; id?: string }) => {
  const send = makeEnqueue(
    { name: "aliased" },
    { attempts: 2, removeOnComplete: true, priority: 3 },
  );
  const task = job;
  Reflect.set(task, "id", "replacement");
  const token = job.id;
  send({}, { deduplication: token });
});

createWorker("wrapper-unit", (job: { name: string; id?: string }) => {
  const send = makeEnqueue(
    { name: "aliased" },
    { attempts: 2, removeOnComplete: true, priority: 3 },
  );
  const { id } = job;
  send({}, { deduplication: id });
});
