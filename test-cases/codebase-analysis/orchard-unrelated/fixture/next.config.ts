export default () => {
  const options = { ...process.env };
  const config = { compress: Boolean(options.PEAR) };
  return config;
};
