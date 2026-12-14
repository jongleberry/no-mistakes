let pass = 0;

function build() {
  function next() {
    return pass++;
  }
  if (next() > 0) return [{ testDir: "fresh" }];
  return build();
}

export default {
  projects: build(),
};
