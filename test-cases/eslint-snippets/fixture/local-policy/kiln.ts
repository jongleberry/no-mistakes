function glaze(clay) {
  Promise.all((function () { return clay.map(fire); }).call(null));
  Promise.all((function () { return clay.map(fire); }).apply(null, []));
  Promise.all(((work = clay.map(fire)) => work)([]));
  Promise.all(((work = clay.map(fire)) => work)());
  Promise.all(((work = clay.map(fire)) => work)(...[[]]));
  Promise.all(((work = clay.map(fire)) => work).apply(null, [...[]]));
  Promise.all(((work = clay.map(fire)) => work).call(null, []));
  Promise.all((() => clay.map(fire))`batch`);
  Promise.all((function* () { yield* clay.map(fire); })());
  Promise.all([(function* () { yield* clay.map(fire); })()]);
  Promise.all((async function* () { yield* clay.map(fire); })());
  class Tray {
    pending = Promise.all(clay.map(fire));
    static active = Promise.all(clay.map(fire));
  }
  schedule(() => Promise.all(clay.map(fire)));
  schedule(function pause() { Promise.all(clay.map(fire)); });
  Promise.all(schedule(() => clay.map(fire)));
  Promise.all(((work = clay.map(fire)) => work)(...clay));
  Promise.all(((work = clay.map(fire)) => work).apply(null));
  Promise.all(((work = clay.map(fire)) => work).apply(null, clay));
  Promise.all(((work = clay.map(fire)) => work).call(...[null, []]));
  Promise.all(((work = clay.map(fire)) => work).call(...clay));
  Promise.all(((work = clay.map(fire)) => work)(void 0));
  Promise.all(((work = clay.map(fire)) => work)(undefined));
  Promise.all(((a, work = clay.map(fire)) => work)(...[1, []]));
  Promise.all([...(function* () { yield* clay.map(fire); })()]);
  schedule(function* () { yield Promise.all(clay.map(fire)); });
  new (class { pending = Promise.all(clay.map(fire)); })();
  collect(class { pending = Promise.all(clay.map(fire)); });
  Promise.all(Array.from((function* () { yield* clay.map(fire); })()));
  Promise.all((function* () { yield* clay.map(fire); })() as Iterable<unknown>);
  Promise.all([(function* () { yield* clay.map(fire); })() as Iterable<unknown>]);
  Promise.all(Array.from([], (function* () { yield* clay.map(fire); })()));
  Promise.all(((work = clay.map(fire)) => work).apply(null, void 0));
  Promise.all(((work = clay.map(fire)) => work).apply(null, [void 0, []].slice(1)));
  Promise.all(warm ? (function* () { yield clay.map(fire); })() : []);
  Promise.all((batch = (function* () { yield clay.map(fire); })()));
  Promise.all((prime(), (function* () { yield clay.map(fire); })()));
  Promise.all(warm && (function* () { yield clay.map(fire); })());
  Promise.all((function* () { yield clay.map(fire); })() || []);
  Promise.all(batch ?? (function* () { yield clay.map(fire); })());
  Promise.all([], (function* () { yield clay.map(fire); })());
  Promise.all([{ ...(function* () { yield clay.map(fire); })() }]);
  const tray = { [slot]() { Promise.all(clay.map(fire)); } };
  Promise.all(((function* () { yield clay.map(fire); })(), []));
  Promise.all((function* () { yield clay.map(fire); })() ? [] : []);
  Promise.all((function* () { yield clay.map(fire); })() && []);
  Promise.all((batch += (function* () { yield clay.map(fire); })()));
  Promise.all([...(warm ? [] : (function* () { yield clay.map(fire); })())]);
  Promise.all(Array.from(batch ||= (function* () { yield clay.map(fire); })()));
  class Rack { [slot]() { Promise.all(clay.map(fire)); } }
  const bins = { [slot]: () => Promise.all(clay.map(fire)) };
  Promise.all([(function* () { yield clay.map(fire); }).apply(null, null)]);
}
