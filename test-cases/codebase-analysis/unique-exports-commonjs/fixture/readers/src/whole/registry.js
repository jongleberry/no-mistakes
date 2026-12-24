const commands = { listed: require('./listed'), run: require('./run') };

module.exports = (name) => commands[name].execute();
