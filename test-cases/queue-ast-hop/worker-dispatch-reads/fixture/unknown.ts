import { Worker } from "bullmq";

new Worker("q", (job) => dispatch(job.name));
new Worker("q", (job) => console.log(dispatch(job.name)));
new Worker("q", (job) => handlers[job[key]]());
new Worker("q", ({ ...rest }) => dispatch(rest));
new Worker("q", (...args) => dispatch(args[0]));
new Worker("q", (job) => console.log(job));
new Worker("q", (job) => job);
new Worker("q", (job) => {
  const alias = job.name;
  dispatch(alias);
});
new Worker("q", wrap((job) => job.name === "a"));
new Worker("q", function () {
  dispatch(arguments[0]);
});
new Worker("q", (job) => {
  const read = () => job.name;
  dispatch(read());
});
new Worker("q", ({ [key]: value }) => dispatch(value));
