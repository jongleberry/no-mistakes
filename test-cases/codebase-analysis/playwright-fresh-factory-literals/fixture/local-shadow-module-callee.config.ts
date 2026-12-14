function defaults() {
  return [{ testDir: "fresh" }];
}

function select() {
  return defaults();
}

function build() {
  function defaults() {
    return [];
  }
  return select();
}

export default {
  projects: build(),
};
