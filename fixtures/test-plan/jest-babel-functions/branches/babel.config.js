module.exports = function (api) {
  api.cache(false);
  if (api.env("test")) return { plugins: ["./plugin"], babelrc: false };
  return { extends: "./base.json", babelrcRoots: true };
};
