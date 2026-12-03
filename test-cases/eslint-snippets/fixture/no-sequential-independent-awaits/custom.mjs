async function load(flag) {
  await first(flag ? "a" : "b");
  await second();
}
