import { jobs } from "./jobs";
import * as all from "./jobs";
import { tasks } from "./public";
export function send(key: string) {
  jobs.mail.add("b", {});
  all.jobs.mail.add("d", {});
  tasks.mail.add("e", {});
  jobs.labels.add("f");
  jobs[key].add("dynamic", {});
}
export function shadow(all: any) {
  all.jobs.mail.add("local", {});
  const jobs = all;
  jobs.mail.add("local", {});
}
import { outbound } from "./relay";
outbound["mail"].add("literal", {});
all.jobs.labels.add("ignore");
import * as registry from "./public";
registry.dispatch.jobs.mail.add("nested", {});
registry.dispatch.jobs.labels.add("ignore");
