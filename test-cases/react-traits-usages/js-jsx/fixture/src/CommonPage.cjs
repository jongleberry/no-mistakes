const { Button } = require("../lib/Button.js");

if (typeof window === "undefined") return;

exports.CommonPage = () => <Button label="Print" />;
