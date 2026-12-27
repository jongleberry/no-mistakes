import { makeWorker } from "./factory-lib";

makeWorker("q", (job) => run({ job }));
makeWorker("q", wrap((job) => send(job.data)));
