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

function addSms(target) {
  target.send = sms.send;
}
const extended = { ...email };
addSms(extended);
new Worker("filled-by-the-callee", (job) => extended[job.name]());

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

const logger = createLogger();
const database = new Database(process.env.DATABASE_URL);
new Worker("logger", async (job) => email[job.name](job, logger));
new Worker("logger-sms", async (job) => sms[job.name](job, logger));
new Worker("database", async (job) => {
  await database.connect(logger);
  await email[job.name](job.data, database);
});
new Worker("handed-on", (job) => dispatch(email, job, logger));
new Worker("handed-on-sms", (job) => dispatch(sms, job, logger));

const handleEmail = async (job) => email[job.name]();
const handleSms = async (job) => sms[job.name]();
new Worker("wrapped", withTracing(handleEmail, logger));
new Worker("wrapped-sms", withTracing(handleSms, logger));

const filled = {};
fill(filled, sms);
new Worker("filled", (job) => email[job.name]() ?? filled[job.name]());

const held = {};
sms.register(held);
new Worker("given-to-a-processor", (job) => email[job.name](held));

const looped = new Map(Object.entries(email));
for (const [name, run] of Object.entries(sms)) {
  looped.set(name, run);
}
new Worker("loop", (job) => looped.get(job.name)(job));

let picked;
({ send: picked } = sms);
new Worker("destructured", (job) => email[job.name]() ?? picked(job));

const { send = sms.send } = email;
new Worker("default", (job) => send(job));

const parts = { jobs: { ...email } };
Object.assign(parts.jobs, sms);
new Worker("member-passed", (job) => parts.jobs[job.name]());

const typed = { all: { jobs: { ...email } } };
Object.assign((typed as Typed).all["jobs"]!, sms);
new Worker("deep-member-passed", (job) => typed.all.jobs[job.name]());

const optional = { jobs: { ...email } };
register(optional?.jobs, sms);
new Worker("optional-member-passed", (job) => optional.jobs[job.name]());

const context = { logger: createLogger(), redis: createRedis() };
sms.connect(context.redis);
Object.assign(this.jobs, sms);
new Worker("shared-member", (job) => dispatch(email, job, context.logger));
new Worker("shared-member-sms", (job) => dispatch(sms, job, context.logger));

const split = { email: { ...email }, sms: {} };
Object.assign(split.sms, sms);
new Worker("other-member", (job) => split.email[job.name]());
new Worker("both-members", (job) => split.email[job.name]() ?? split.sms[job.name]());
new Worker("any-member", (job) => split[job.queue][job.name]());
new Worker("whole-binding", (job) => dispatch(split, job));

const service = {
  jobs: { ...email },
  api: { run: (job) => service.jobs[job.name]() },
};
Object.assign(service.jobs, sms);
new Worker("read-by-a-member", (job) => service.api.run(job));

const app = createApp(email);
Object.assign(app.handlers, sms);
new Worker("not-a-literal", (job) => app.router.dispatch(job));

// A member that is read as a value is only that member.
const kept = { email: { ...email }, sms: {} };
Object.assign(kept.sms, sms);
new Worker("passed-member", (job) => run(kept.email, job));
new Worker("guarded-member", (job) => {
  if (!(job.name in kept.email)) throw new Error(job.name);
  return kept.email[job.name](job);
});
new Worker("factory-member", createHandler(kept.email));
new Worker("method-of-member", (job) => kept.email.send.call(null, job));
new Worker("unknown-method", (job) => kept.run(job));

sms.listen(context.redis);
new Worker("shared-logger", (job) => email[job.name](job, context.logger));

// The whole path is compared, not only its first name.
const nest = { jobs: { email: { ...email }, sms: {} } };
Object.assign(nest.jobs.sms, sms);
new Worker("deeper-member", (job) => nest.jobs.email[job.name]());
new Worker("deeper-passed", (job) => run(nest.jobs.email, job));
new Worker("outer-member", (job) => run(nest.jobs, job));
new Worker("same-deeper-member", (job) => nest.jobs.sms[job.name]());

// A call on what a member's call returns reads that member only.
const chained = { email: { ...email }, sms: {} };
Object.assign(chained.sms, sms);
new Worker("chained-catch", (job) => chained.email[job.name](job.data).catch(report));
new Worker("chained-then", (job) => chained.email.load().then(run));
new Worker("chained-deeper", (job) => chained.email.find(job).options.run());
new Worker("chained-new", (job) => new chained.email.Job(job).run());
new Worker("chained-whole", (job) => chained.pick(job).then(run));
new Worker("tagged-method", (job) => chained.pick`${job.name}`);

// What a call was given as a member adds to what a handler shows, and does not
// stand in for it.
sms.start(config.redis);
new Worker("unnamed-member", (job) => runner.run(job, config.queue));
const shared = { redis: createRedis(), queue: "emails" };
sms.start(shared.redis);
new Worker("unnamed-literal-member", (job) => runner.run(job, shared.redis));

const settings = loadSettings();
function connectSms(connection) {
  sms.connect(connection);
}
connectSms(settings.redis);
new Worker("member-to-helper", (job) => email[job.name](job, settings.smtp));

function addSms(target) {
  target.send = sms.send;
}
const pool = { jobs: { ...email } };
addSms(pool.jobs);
new Worker("member-filled-by-the-callee", (job) => pool.jobs[job.name]());
