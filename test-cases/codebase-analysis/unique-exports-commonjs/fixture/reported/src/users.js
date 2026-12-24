module.exports = {
  maxLength: 40,
  slugify(text) {
    return text.trim().replaceAll(' ', '_');
  },
};
