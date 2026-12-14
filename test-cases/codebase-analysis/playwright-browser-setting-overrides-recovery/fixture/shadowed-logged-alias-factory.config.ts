const id = "data-pw";
const selectedId = id;
console.log(selectedId);

function build() {
  const id = "desktop";
  return [{ name: id, testDir: "e2e", use: { testIdAttribute: selectedId } }];
}

export default { projects: build() };
