package main

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"time"
)

// Invoke only the explicitly built, disposable comparison. The test launches
// its own isolated ledger on a private Unix socket and removes it on exit.
func compareLedger(dir string, plan []byte) error {
	work, err := os.MkdirTemp("", "ev01-")
	if err != nil {
		return err
	}
	defer os.RemoveAll(work)
	trace := filepath.Join(work, "plan.json")
	if err = os.WriteFile(trace, plan, 0600); err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(context.Background(), 90*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, filepath.Join(dir, "ledger.test"), "-test.run", "^TestEV01ProcessRecovery$", "-test.v", "-test.timeout=75s")
	cmd.Dir = work
	cmd.Env = []string{"EV01_TRACE=" + trace, "EV01_BINARY=" + filepath.Join(dir, "energy"), "TMPDIR=" + work}
	out, err := cmd.CombinedOutput()
	if err != nil {
		return fmt.Errorf("build the disposable adapter with make ledger first: %w\n%s", err, out)
	}
	if !bytes.Contains(out, []byte("--- PASS: TestEV01ProcessRecovery ")) {
		return errors.New("missing recovery comparison")
	}
	fmt.Print(string(out))
	return nil
}
