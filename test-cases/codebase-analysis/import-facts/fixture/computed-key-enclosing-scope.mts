function verify() {}
function unproven() {}

export function computedMethodKeyEnclosing() {
  const registry = {
    [{ ...{ get key() { verify(); return "run" } } }.key]() {
      unproven();
    },
  };
  void registry;
}

export function computedFunctionKeyEnclosing() {
  const registry = {
    [{ ...{ get key() { verify(); return "run" } } }.key]: function () {
      unproven();
    },
  };
  void registry;
}

export function computedArrowKeyEnclosing() {
  const registry = {
    [{ ...{ get key() { verify(); return "run" } } }.key]: () => {
      unproven();
    },
  };
  void registry;
}

export function directComputedCallEnclosing() {
  const registry = {
    [verify()]() {
      unproven();
    },
  };
  void registry;
}

export function staticBodiesStayNested() {
  const registry = {
    method() { unproven(); },
    function: function () { unproven(); },
    arrow: () => { unproven(); },
  };
  void registry;
}
