function build() {
  console.log("loading interpolated name");
  return [{ name: `fresh-${"1"}`, testDir: "fresh" }];
}

export default {
  projects: build(),
};
