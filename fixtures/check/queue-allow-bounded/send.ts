import { jobs } from "./queue";

await jobs.add("send", {}, { removeOnComplete: true, removeOnFail: 100 });
