export default {
  test: {
    include: ["**/*.(unit|integration).(fast|slow).(spec|test).ts?(x)"],
    exclude: ["**/*.(unit|integration).(slow|manual).(spec|test).ts?(x)"],
  },
};
