import { Worker } from "bullmq";
import * as email from "./email/processors";
import * as sms from "./sms/processors";
import { handle } from "./handle";

new Worker("inline", async (job) => email[job.name]());
new Worker("module", sms);
new Worker("both", async (job) => email[job.name]() ?? sms[job.name]());

function byName(job) {
  return email[job.name]();
}
new Worker("function", byName);
new Worker("function-again", byName, { concurrency: 2 });

function recurse(job) {
  return recurse(job) ?? wrapped(job);
}
const wrapped = (job) => sms[job.name]();
new Worker("chain", (job) => recurse(job));

const registry = { ...email, ...sms };
new Worker("registry", (job) => registry[job.name]());

class Handler {
  run(job) {
    return sms[job.name]();
  }
}
new Worker("class", (job) => new Handler().run(job));

new Worker("locals", async (job) => {
  const data = job.data;
  report(data);
  let result;
  result = await email[job.name](data);
  return result;
});

new Worker("parameter", (email) => email.data);
new Worker("parameter-and-module", (email) => sms[email.name]());
new Worker("type-only", (job: typeof sms) => email[job.name]());
new Worker("imported", handle);
new Worker("member", this.handle);
new Worker("missing");
new Worker("spread", ...handlers);
new Worker(...names, (job) => email[job.name]());

const assigned = { ...email };
Object.assign(assigned, sms);
new Worker("passed", (job) => assigned[job.name]());

const member = { ...email };
member.send = sms.send;
new Worker("member-written", (job) => member[job.name]());

const nested = { jobs: { ...email } };
nested.jobs["send"] = sms.send;
new Worker("nested-written", (job) => nested.jobs[job.name]());

let reassigned = email;
reassigned = sms;
new Worker("reassigned", (job) => reassigned[job.name]());

let later;
later = sms;
new Worker("declared-empty", (job) => email[job.name]() ?? later);

const spread = [email];
register(...spread);
new Worker("spread-argument", (job) => spread[0][job.name]());

const map = new Map([["sendWelcome", email.sendWelcome]]);
map.set("sendCode", sms.sendCode);
new Worker("map-set", (job) => map.get(job.name)(job));

const list = [email.sendWelcome];
list?.push(sms.sendCode);
new Worker("list-push", (job) => list[job.id](job));

const deep = { jobs: new Map([["sendWelcome", email.sendWelcome]]) };
(deep as Deep).jobs!.set("other", email.other).set("sendCode", sms.sendCode);
new Worker("nested-set", (job) => deep.jobs.get(job.name)(job));

const trimmed = new Map([["sendWelcome", email.sendWelcome]]);
trimmed.delete("x");
new Worker("method-without-a-module", (job) => trimmed.get(job.name)(job));
