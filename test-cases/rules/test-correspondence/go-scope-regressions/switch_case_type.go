package widget

func switchGuard(value any) {
	switch SwitchGuard := value.(type) {
	case SwitchGuard:
		_ = SwitchGuard
	}
}
