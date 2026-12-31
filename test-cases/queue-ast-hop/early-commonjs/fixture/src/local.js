const tags = new Set();
tags.add("send");
const cart = { add(item) { return item; } };
cart.add("send", {});
const store = { getCart() { return cart; } };
store.getCart().add("send", {});
