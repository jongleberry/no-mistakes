import { writeRow } from "./sink.mjs";

export function forEachWithDefault(rows, cb = writeRow) {
  return rows.map((row) => cb(row));
}

export function exemptedForwarder(rows, cb) {
  return rows.map((row) => cb(row));
}

export function forwardToExempted(rows, cb) {
  return exemptedForwarder(rows, cb);
}

export function getBatch() {
  return (rows, cb) => rows.map((row) => cb(row));
}

export function batchViaLocalHelper(rows, cb) {
  function run() {
    for (const row of rows) {
      cb(row);
    }
  }
  return run();
}

export function makeUncalledClosure(rows, cb) {
  return function run() {
    for (const row of rows) {
      cb(row);
    }
  };
}

export function batchViaNamedIteratorStep(rows, cb) {
  const step = (row) => cb(row);
  return rows.map(step);
}

export function makeUncalledGenerator(rows, cb) {
  function* run() {
    for (const row of rows) {
      cb(row);
      yield row;
    }
  }
  return run();
}

export function invokeOne(fn) {
  return fn();
}

export function invokeAll(fns) {
  return fns.map(invokeOne);
}

export function prepareBound(rows, cb) {
  const step = (row) => cb.bind(null, row);
  return rows.map(step);
}

export function batchShadowed(rows, cb) {
  const step = (row) => cb(row);
  if (rows.length === -1) {
    return step(0);
  }
  {
    const step = Math.abs;
    return rows.map(step);
  }
}

export function innerWithOwnQuery(rows, cb) {
  writeRow(rows[0]);
  for (const row of rows) {
    cb(row);
  }
}

export function outerWithClean(groups, cb) {
  for (const group of groups) {
    innerWithOwnQuery(group, cb);
  }
}

export function callWithShadow(rows, writeRow) {
  return forEachWithDefault(rows, writeRow);
}

export function outerViaExemptedLocal(rows, cb) {
  function exemptedForwarder() {
    for (const row of rows) {
      cb(row);
    }
  }
  return exemptedForwarder();
}

const customHandlers = {
  map(fn) {
    return fn;
  },
};

export function saveCustomMapHandler(cb) {
  const step = (row) => cb(row);
  return customHandlers.map(step);
}

export function batchReassignedStep(rows, cb) {
  function step(row) {
    return cb(row);
  }
  // oxlint-disable-next-line no-func-assign
  step = Math.abs;
  return rows.map(step);
}

export function batchReassignedLetStep(rows, cb) {
  let step = (row) => cb(row);
  step = Math.abs;
  return rows.map(step);
}

export function batchUncalledIterPlusDirect(rows, cb) {
  function step(row) {
    return cb(row);
  }
  function uncalled() {
    return rows.map(step);
  }
  void uncalled;
  return step(1);
}
