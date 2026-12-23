// Two names that fill each other, read from one side first.
let first = require("@app/settings").Setting;
let second;
second = first;
first = second;
new first({ key: "cycle-first" });
new second({ key: "cycle-first-other" });

// The same cycle, read from the other side first.
let third = require("@app/settings").Setting;
let fourth;
fourth = third;
third = fourth;
new fourth({ key: "cycle-second" });
new third({ key: "cycle-second-other" });

// A cycle that walks into the module it loads.
let tree = require("@app/settings");
let branch = tree.default;
tree = branch;
new branch.Setting({ key: "cycle-member-inner" });
new tree.Setting({ key: "cycle-member-outer" });

// Nothing fills this cycle, so neither name is a row.
var empty = hollow;
var hollow = empty;
new empty({ key: "cycle-empty" });
new hollow({ key: "cycle-empty-other" });
