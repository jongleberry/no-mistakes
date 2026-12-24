let dbm;

exports.setup = function (options) {
  dbm = options.dbmigrate;
};

exports.up = (db) => db.runSql('select 1');
exports.down = () => null;
exports._meta = { version: 1 };
