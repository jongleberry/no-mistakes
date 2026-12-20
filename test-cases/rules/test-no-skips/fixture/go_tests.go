package sample_test

import (
	tst "testing"
)

func TestDirectSkips(t *tst.T) {
	t.Skip()
	t.Skipf("reason %d", 1)
	t.SkipNow()
}

func TestConditionalSkip(t *tst.T) {
	if true {
		t.Skip("only when enabled")
	}
}

func TestSubtestSkip(t *tst.T) {
	t.Run("child", func(st *tst.T) {
		st.Skip("child skipped")
	})
}

func TestFakeSkip(t *tst.T) {
	fake := struct{ Skip func() }{}
	fake.Skip()
}

func siblingHelper(t *tst.T) {
	t.Skip("helper ignored")
}
