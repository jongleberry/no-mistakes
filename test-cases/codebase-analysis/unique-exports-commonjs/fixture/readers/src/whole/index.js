const passedOn = require('./passed-on');

const plugins = [require('./listed')];

module.exports = (app) => {
  app.register(passedOn);
  plugins.forEach((plugin) => app.register(plugin));
  return { ...require('./spread') };
};
