function load() { return fetch("/branch"); }

export function BranchingTree(a, b) {
  const leaf = { render: () => null };
  const tree = {
    render: () => null,
    left: { render: () => null, right: { render: load } },
    right: leaf,
  };
  let node = tree;
  if (a) node = node.left;
  if (b) node = node.right;
  fetch("/root");
  return node.render();
}
