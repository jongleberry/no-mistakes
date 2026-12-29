export default {
  root: ["bo", "x"].join(""),
  test: {
    include: ["test/**/*.(unit|integration).(fast|slow).(spec|test).ts?(x)"],
    exclude: ["**/*.(unit|integration).(slow|manual).(spec|test).ts?(x)"],
  },
};
