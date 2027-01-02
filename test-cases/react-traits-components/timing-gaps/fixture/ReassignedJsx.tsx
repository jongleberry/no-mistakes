function Fetching() {
  fetch("/jsx");
  return null;
}

function Empty() {
  return null;
}

export function ReassignedTag(flag) {
  let View = Fetching;
  if (flag) View = Empty;
  return <View />;
}

export function ReassignedNamespaceTag(flag) {
  let ns = { View: Fetching };
  if (flag) ns = { View: Empty };
  return <ns.View />;
}

export function NamespaceWithReassignedMember(flag) {
  let View = Fetching;
  if (flag) View = Empty;
  const ns = { View };
  return <ns.View />;
}

export function NamespaceSiblingQuiet(flag) {
  let ns = { View: Empty, Other: Fetching };
  if (flag) ns = { View: Empty, Other: Fetching };
  return <ns.View />;
}

export function DeferredReassignedTag(flag) {
  let View = Fetching;
  if (flag) View = Empty;
  return <button onClick={() => <View />}>Go</button>;
}
