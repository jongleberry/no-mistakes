exports.logged = (run) => (...args) => {
  console.log(args);
  return run(...args);
};
