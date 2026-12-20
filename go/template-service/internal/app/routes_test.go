package app

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// itemsRoutesSource returns the source of every feature's handler file, where
// routes are registered. Add your feature's directory here.
func itemsRoutesSource(t *testing.T) string {
	t.Helper()
	var b strings.Builder
	for _, file := range []string{"../items/handler.go"} {
		src, err := os.ReadFile(filepath.FromSlash(file))
		if err != nil {
			t.Fatal(err)
		}
		b.Write(src)
	}
	return b.String()
}
