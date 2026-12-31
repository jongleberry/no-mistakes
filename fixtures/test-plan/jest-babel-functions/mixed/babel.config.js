function config(api) {
  const nested = () => { return { plugins: ["./unused"] }; };
  if (api.env("test")) return { plugins: ["./plugin"] };
  return nested();
}
module.exports = config;
