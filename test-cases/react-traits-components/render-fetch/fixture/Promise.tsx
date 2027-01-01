export function Executor() {
  new Promise(resolve => { fetch("/executor").then(resolve); })
    .then(() => fetch("/continuation"));
  const task = Promise.resolve(1);
  task.then(() => fetch("/then")).catch(() => fetch("/catch"));
  return <div />;
}
