package wrap

import "example.org/crossembed3/scores"

type ByScore struct{ scores.Scores }

func (ByScore) Unused() int { return 0 }
