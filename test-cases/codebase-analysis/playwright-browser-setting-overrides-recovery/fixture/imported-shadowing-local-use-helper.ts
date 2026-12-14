const options = { trace: "off", testIdAttribute: "data-root" };
Object.assign(options, { trace: "on" });

class Box {
  constructor(readonly value: unknown) {}
}

export function makeProject() {
  const options = { testIdAttribute: "data-pw" };
  return { name: "clean", testDir: "e2e", use: options };
}

export function makeMutatedProject() {
  const options = { testIdAttribute: "data-pw" };
  const alias = options;
  Object.assign(alias, { trace: "on" });
  return { name: "mutated", testDir: "e2e", use: options };
}

export function makeMemberMutatedProject() {
  const options: Record<string, string> = { testIdAttribute: "data-pw", x: "1" };
  let temp: Record<string, string> = {};
  var reassigned = "a";
  var reassigned = "b";
  reassigned = "c";
  ({ temp } = { temp: options });
  options.trace = reassigned;
  options["other"] = "1";
  delete options.x;
  new Box(temp);
  return { name: "member-mutated", testDir: "e2e", use: options };
}
