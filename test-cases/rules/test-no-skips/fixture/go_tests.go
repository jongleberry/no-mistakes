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

func BenchmarkSkip(b *tst.B) { b.Skip() }

func FuzzSkip(f *tst.F) {
	f.Fuzz(func(t *tst.T, value string) { t.Skip() })
	f.Skip()
}

func TestShadowedSkipRestoresOuterT(t *tst.T) {
	{
		t := struct{ Skip func() }{}
		t.Skip()
	}
	t.Skip()
}
