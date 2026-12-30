package aliases

type Source struct{}

func (Source) Read() int { return 0 }

type Local = Source
type Other struct{}

func (Other) Write() int { return 0 }

type Original struct{}

func (Original) Print() int { return 0 }
