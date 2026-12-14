const shared = [{ name: "shared", testDir: "fresh" }];

function build() {
  shared.push({ name: "extra", testDir: "extra" });
  return [{ name: "smoke", testDir: "fresh" }];
}

export default {
  projects: [...build(), ...shared],
};
