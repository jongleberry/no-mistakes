function loadReport() {
  return fetch("/deep-report");
}

function noop(_cb?: () => unknown) {
  return null;
}

export function DeepPathFallback(flag: boolean, chain: any) {
  const run = flag
    ? noop
    : chain.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a;
  return run(loadReport);
}

export function DeepPathDeferred(flag: boolean, chain: any) {
  const run = flag
    ? noop
    : chain.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a;
  return <button onClick={() => run(loadReport)}>Run</button>;
}

export function SeenPathStaysQuiet(flag: boolean) {
  let run = noop;
  if (flag) run = noop;
  const pick = flag ? run : run;
  return pick(loadReport);
}

export function SelfAssignedSeenStaysQuiet(flag: boolean) {
  let run = noop;
  if (flag) run = run;
  return run(loadReport);
}
