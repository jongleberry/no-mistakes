let cb = () => {};
cb = () => fetch("/replacement");
setTimeout(cb, 100);
