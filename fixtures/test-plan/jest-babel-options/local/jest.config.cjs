module.exports = { transform: { ".+": ["babel-jest", { configFile: require.resolve("./explicit.cjs"), babelrcRoots: true }] } };
