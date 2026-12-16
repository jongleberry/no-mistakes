import { jobs } from "./queue";

await jobs.add("send", {}, { removeOnFail: false });
