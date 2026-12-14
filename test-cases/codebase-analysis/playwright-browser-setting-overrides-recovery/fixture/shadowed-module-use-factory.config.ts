const id = "data-pw";
const sharedUse = { testIdAttribute: id };

function build() {
  const id = "desktop";
  return [{ name: id, testDir: "e2e", use: sharedUse }];
}

export default { projects: build() };
