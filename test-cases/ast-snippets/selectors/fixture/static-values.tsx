const BASE = "base";
const ALIAS = BASE;
const CYCLE_A: string = CYCLE_B;
const CYCLE_B: string = CYCLE_A;
const NESTED = { key: "spread-before", ...{} };
const SPREAD_BEFORE = { ...window.defaults, key: "after-spread" };
const DYNAMIC_KEY = { key: "before-dynamic", [window.name]: "x" };
const ACCESSORS = {
  get key() {
    return "getter";
  },
  method() {
    return "method";
  },
};
const SHORT = "shorthand";
const BY_NAME = { [window.name]: "dyn", SHORT, numbers: 1, ["literal-key"]: "literal-key-value" };
const ARRAY = ["array-item"];
const DELETED = { key: "deleted" };
delete DELETED.key;
const COUNTED = { key: "counted" };
COUNTED.key++;
const ASSIGNED = { key: "object-assigned" };
Object.assign(ASSIGNED, window.extra);
const PATTERNED = { key: "patterned" };
[PATTERNED.key] = window.list;
const CAST_WRITE = { key: "cast-write" };
(CAST_WRITE as any).key = window.name;
const READ_ONLY = { key: "only-read" };
Object.assign({}, READ_ONLY);
let REBOUND = { key: "rebound-object" };
REBOUND = window.ids;

let moduleChanged = "module-start";
moduleChanged = window.name;
let moduleMaybe = "module-maybe";
if (window.flag) moduleMaybe = window.name;

export const Arrow = ({ on, other }) => {
  let arrowChanged = "arrow-start";
  arrowChanged = other();
  let arrowMaybe = "arrow-maybe";
  if (on) arrowMaybe = other();
  return (
    <div
      data-arrow-changed={arrowChanged}
      data-arrow-maybe={arrowMaybe}
      data-module-changed={moduleChanged}
      data-module-maybe={moduleMaybe}
    />
  );
};

function recursive(n: number): string {
  return n ? recursive(n - 1) : "recursion-end";
}
function outer() {
  const inner = () => "nested-return";
  class Local {
    name() {
      return "class-return";
    }
  }
  return "outer-return";
}
async function later() {
  return "async-return";
}
function* many() {
  return "generator-return";
}
const expression = function () {
  return "function-expression";
};
let rebound = () => "rebound-helper";
rebound = window.helper;

export function Page({ show, ids, list }) {
  let empty = null;
  empty = "after-null";
  let chosen = undefined;
  chosen ??= "after-nullish";
  let counter = "counter";
  counter += "!";
  let swapped = "swapped";
  [swapped] = list;
  let looped = "looped";
  for (looped of list) void 0;
  let added = "added-first";
  added = "added-second";
  const { destructured } = ids;
  const named = ids.make("member-call-argument");
  const flag = "flag";
  // Writes that may not run keep what the name can already hold.
  let braceless = "braceless-start";
  if (show) braceless = list();
  let chosenBy;
  if (show) chosenBy = "then-value";
  else chosenBy = list();
  let called = "callback-start";
  list.forEach(() => {
    called = show;
  });
  let fallen = "or-start";
  fallen ||= show;
  let guarded = "guarded-start";
  show && (guarded = list());
  let tried = "tried-start";
  try {
    tried = list();
  } catch {}
  let repeated = "repeated-start";
  for (const item of list) repeated = item;
  let switched = "switched-start";
  switch (show) {
    case 1:
      switched++;
  }
  // These run whenever the component does.
  let always = "always-start";
  void 0, (always = list());
  // Nothing is written when there is nothing to loop over.
  let headed = "headed-start";
  for ([headed] in ids) void 0;
  const WRITTEN_MAP = { a: "written-any" };
  WRITTEN_MAP.b = window.name;
  return (
    <div
      data-alias={ALIAS}
      data-cycle={CYCLE_A}
      data-nested={NESTED.key}
      data-spread-before={SPREAD_BEFORE.key}
      data-dynamic-key={DYNAMIC_KEY.key}
      data-getter={ACCESSORS.key}
      data-method={ACCESSORS.method}
      data-shorthand={BY_NAME.SHORT}
      data-literal-key={BY_NAME["literal-key"]}
      data-optional={BY_NAME?.SHORT}
      data-optional-computed={BY_NAME?.[show]}
      data-optional-call={expression?.()}
      data-optional-other={ids!}
      data-array={ARRAY[0]}
      data-deleted={DELETED.key}
      data-counted={COUNTED.key}
      data-assigned={ASSIGNED.key}
      data-patterned={PATTERNED.key}
      data-cast-write={CAST_WRITE.key}
      data-read-only={READ_ONLY.key}
      data-rebound-object={REBOUND.key}
      data-prop-member={ids.save}
      data-prop-call={ids.make()}
      data-global={window.name}
      data-recursive={recursive(1)}
      data-outer={outer()}
      data-async={later()}
      data-generator={many()}
      data-rebound-helper={rebound()}
      data-null={empty}
      data-nullish={chosen}
      data-counter={counter}
      data-swapped={swapped}
      data-looped={looped}
      data-added={added}
      data-destructured={destructured}
      data-named={named}
      data-and={flag && "and-right"}
      data-or={show || BASE}
      data-wrapped={(BASE as string)!}
      data-satisfies={BASE satisfies string}
      data-braceless={braceless}
      data-chosen-by={chosenBy}
      data-called={called}
      data-fallen={fallen}
      data-guarded={guarded}
      data-tried={tried}
      data-repeated={repeated}
      data-switched={switched}
      data-always={always}
      data-headed={headed}
      data-written-any={WRITTEN_MAP[show]}
      data-written-named={WRITTEN_MAP.a}
    />
  );
}

const TICK = `tick-const`;
const TICKS = { a: `tick-member` };
const tickHelper = () => `tick-helper`;
const KEYS = { save: "key-save", other: "key-other" };
KEYS[`save`] = window.name;
const PAIR = { save: "pair-save", remove: "pair-remove" };
const QUOTED = { [`a`]: "quoted-computed" };
const ROW = "const-row";
const ROW_NAME = ROW;
function rowFor(name: string) {
  return ROW;
}
const rowArrow = (name: string) => `tick-row`;
const rowConstArrow = (name: string) => ROW;
const rowByName = (name: string) => ROW_NAME;

export function Ticks({ flag }) {
  return (
    <div
      data-tick={TICK}
      data-tick-helper={tickHelper()}
      data-tick-member={TICKS.a}
      data-tick-key={TICKS[`a`]}
      data-tick-branch={flag ? `tick-on` : "tick-off"}
      data-tick-and={flag && `tick-and`}
      data-tick-written-named={KEYS.save}
      data-tick-written-any={KEYS[flag]}
      data-optional-key={PAIR?.["save"]}
      data-optional-tick={PAIR?.[`remove`]}
      data-quoted-computed={QUOTED.a}
      data-row={rowFor(flag)}
      data-row-arrow={rowArrow(flag)}
      data-row-const={rowConstArrow(flag)}
      data-row-renamed={rowByName(flag)}
    />
  );
}

// A write that always runs starts again from itself; a later write still counts.
export function Rewrites({ props, flag }) {
  let late;
  late = props.id;
  if (!late) late = "late-fallback";
  let other = "other-kept";
  other = other || props.id;
  let either = "either-kept";
  either = flag ? "either-new" : (either as string);
  let drafted = "draft-dropped";
  drafted = "draft-final";
  let cleared = "cleared-dropped";
  cleared = null;
  let reset = "reset-dropped";
  reset = undefined;
  let suffixed = "suffixed-old";
  suffixed = suffixed + "-x";
  let passed = "passed-old";
  passed = props.format(passed);
  let swapped = "swap-old";
  [swapped] = [swapped, props.id];
  let looped = "loop-old";
  for (looped of [looped, "loop-item"]) void 0;
  let appended = "append-old";
  appended += "!";
  let stepped = "step-old";
  stepped++;
  let defaulted = "default-old";
  ({ id: defaulted = defaulted } = props);
  let listed = "list-old";
  [listed = listed] = flag;
  let filler;
  let lazy = "lazy-old";
  [filler = (lazy = props.id)] = flag;
  let shorthand = "short-old";
  ({ filler = (shorthand = props.id) } = props);
  let early = "early-kept";
  const reader = <i data-read-first={early} />;
  early = "early-late";
  let nested = "nested-dropped";
  const change = () => {
    nested = "nested-later";
  };
  nested = "nested-final";
  let ids = { save: "object-dropped" };
  ids = { save: "object-final" };
  let getId;
  getId = props.getId;
  if (!getId) getId = () => "helper-fallback";
  return (
    <div
      data-late={late}
      data-other={other}
      data-either={either}
      data-drafted={drafted}
      data-cleared={cleared}
      data-reset={reset}
      data-suffixed={suffixed}
      data-passed={passed}
      data-swapped={swapped}
      data-looped={looped}
      data-appended={appended}
      data-stepped={stepped}
      data-defaulted={defaulted}
      data-listed={listed}
      data-lazy={lazy}
      data-short={shorthand}
      data-nested={nested}
      data-object={ids.save}
      data-any-object={ids[flag]}
      data-get={getId()}
    />
  );
}

// A function declaration can be called before a write that stands above it.
export function Hoisted() {
  let id = "early-a";
  render();
  id = "early-b";
  let via = "via-a";
  show();
  via = "via-b";
  let map = { save: "map-a" };
  map = { save: "map-b" };
  let make = () => "make-a";
  make = () => "make-b";
  return [render(), show(), own()];
  function render() {
    return <i data-hoisted={id} data-hoisted-member={map.save} data-hoisted-call={make()} />;
  }
  function show() {
    return draw();
  }
  function draw() {
    return <i data-hoisted-via={via} />;
  }
  function own() {
    let inner = "inner-a";
    inner = "inner-b";
    return <i data-hoisted-inner={inner} />;
  }
}

// An arrow cannot be called before it stands.
export function Placed() {
  let id = "placed-a";
  id = "placed-b";
  const render = () => <i data-placed={id} />;
  return render();
}
