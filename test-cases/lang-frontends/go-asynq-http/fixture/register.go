package asynqhttp

func RegisterDelegated(mux *TaskMux) {
	mux.HandleFunc("mail:delegated", handleDelegated)
}
