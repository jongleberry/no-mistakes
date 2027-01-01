package order

import (
	"fmt"
	"testing"
)

func TestOpal(t *testing.T)  {}
func SpareOpal(t *testing.T) {}

type opalDrill struct{}

func (opalDrill) TestMethod() {}

const TestQuartz = 1

type BenchmarkSlate struct{}

var FuzzFlint = 3

func Testwrong(t *testing.T)     {}
func TestWrong(b *testing.B)     {}
func TestMain(m *testing.M)      { m.Run() }
func BenchmarkOpal(b *testing.B) {}
func FuzzOpal(f *testing.F)      {}
func ExampleSpareOpal()          {}
func Example() {
	// Output:
}

func TestReturning(t *testing.T) int { return 2 }
func TestPair(a, b *testing.T)       {}
func TestValue(t testing.T)          {}
func TestEmpty()                     {}
func ExampleTestOpal() {
	fmt.Println("jade")
	// Unordered output: jade
}

func Example_before() {
	// Output: jade
	fmt.Println("jade")
}

func Example_nested() {
	if true {
		// Output: jade
		fmt.Println("jade")
	}
}

func Example_superseded() {
	// Output: jade
	fmt.Println("jade")
	// Notes only.
}

func Example_group() {
	// Notes only.
	// Output: jade
	fmt.Println("jade")
}
