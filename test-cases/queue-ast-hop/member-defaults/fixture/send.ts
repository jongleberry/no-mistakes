import { Jobs, jobs } from "./owner";
Jobs.q.add("with-default", {});
jobs.retry.add("without-default", {});
