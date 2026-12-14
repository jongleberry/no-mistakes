declare const mutate: (value: unknown) => void;

const id = "data-pw";
const selectedId = id;
console.log(selectedId);

const sharedUse = { testIdAttribute: "data-stale" };
mutate(sharedUse);

function build() {
  return [
    { name: "logged-alias", testDir: "e2e", use: { testIdAttribute: selectedId } },
    { name: "mutated-obj", testDir: "e2e", use: sharedUse },
  ];
}

export default {
  projects: build(),
};
