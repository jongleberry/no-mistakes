const makeTransform = () => ({ ".+": "babel-jest" });
module.exports = { transform: { ...makeTransform() } };
