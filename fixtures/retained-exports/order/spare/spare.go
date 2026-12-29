package priority

type spare int

func (s spare) Less(i, j int) bool { return false }
