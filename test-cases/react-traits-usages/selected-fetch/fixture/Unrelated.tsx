class ApiError extends Error {
  constructor(message) { super(message); }
}

export function Column(column, row) {
  if (!row) throw new ApiError("missing row");
  return column.render(row);
}

export function Handler(props, type) {
  if (!type) throw new ApiError("missing type");
  return props.handlers[type]();
}

export function Unused() {
  class Local {
    load() { return fetch("/unused"); }
  }
  return null;
}

export function Nested() {
  class Local {
    render() { return items.map(() => fetch("/nested")); }
  }
  return null;
}
