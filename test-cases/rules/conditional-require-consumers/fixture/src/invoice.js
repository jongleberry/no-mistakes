exports.total = (lines) => lines.reduce((sum, line) => sum + line.cents, 0);
