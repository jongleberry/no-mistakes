module.exports = {
  separator: '-',
  slugify(text) {
    return text.toLowerCase().replaceAll(' ', '-');
  },
};
