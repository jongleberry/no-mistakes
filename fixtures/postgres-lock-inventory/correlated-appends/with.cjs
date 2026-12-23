const { read } = require("@example/db");
// Plain strings: a `sql` tag loaded with `require` is not trusted.

// Inside `with`, `p` can read a getter on `scope`, so two reads can differ.
function parameterInWith(p, scope) {
  let query = "SELECT id FROM parameter_in_with";
  with (scope) {
    if (p) {
      if (!p) query += " FOR UPDATE";
    }
  }
  return read(query);
}

function constantInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM constant_in_with";
  with (scope) {
    if (c !== undefined) {
      if (c === undefined) query += " FOR UPDATE";
    }
  }
  return read(query);
}

function constantTruthInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM constant_truth_in_with";
  with (scope) {
    if (c) {
      if (!c) query += " FOR UPDATE";
    }
  }
  return read(query);
}

// The clean twin: without `with`, both tests of `c` agree and nothing locks.
function constantTruthWithoutWith(load) {
  const c = load();
  let query = "SELECT id FROM constant_truth_without_with";
  if (c) {
    if (!c) query += " FOR UPDATE";
  }
  return read(query);
}

function ternaryInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM ternary_in_with";
  with (scope) {
    if (c) c ? null : (query += " FOR UPDATE");
  }
  return read(query);
}

function andInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM and_in_with";
  with (scope) {
    if (!c) c && (query += " FOR UPDATE");
  }
  return read(query);
}

function orInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM or_in_with";
  with (scope) {
    if (c) c || (query += " FOR UPDATE");
  }
  return read(query);
}

function copyInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM copy_in_with";
  with (scope) {
    const d = !c;
    if (c) {
      if (d) query += " FOR UPDATE";
    }
  }
  return read(query);
}

function closureInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM closure_in_with";
  with (scope) {
    (() => {
      if (c) {
        if (!c) query += " FOR UPDATE";
      }
    })();
  }
  return read(query);
}

function concatHoleInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM concat_hole_in_with";
  with (scope) {
    query += c ? "" : c ? " FOR UPDATE" : "";
  }
  return read(query);
}

// The clean twin: without `with`, the inner test of `c` agrees with the outer.
function concatHoleWithoutWith(load) {
  const c = load();
  let query = "SELECT id FROM concat_hole_without_with";
  query += c ? "" : c ? " FOR UPDATE" : "";
  return read(query);
}

function andValueInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM and_value_in_with";
  with (scope) {
    query += c ? "" : (c && " FOR UPDATE");
  }
  return read(query);
}

function coalesceInWith(load, scope) {
  const c = load();
  let query = "SELECT id FROM coalesce_in_with";
  with (scope) {
    if (c == null) c ?? (query += " FOR UPDATE");
  }
  return read(query);
}

// A literal is folded to its value even inside `with`, so nothing is listed.
function literalInWith(scope) {
  const c = "";
  let query = "SELECT id FROM literal_in_with";
  with (scope) {
    if (c) query += " FOR UPDATE";
  }
  return read(query);
}

module.exports = {
  parameterInWith,
  constantInWith,
  constantTruthInWith,
  constantTruthWithoutWith,
  ternaryInWith,
  andInWith,
  orInWith,
  copyInWith,
  closureInWith,
  concatHoleInWith,
  concatHoleWithoutWith,
  andValueInWith,
  coalesceInWith,
  literalInWith,
};
