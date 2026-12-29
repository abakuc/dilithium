// Command dilithium runs a synthetic comparison or serves the local inspector.
package main

import (
	"bytes"
	"context"
	"crypto/sha256"
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"github.com/tetratelabs/wazero"
	"io"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"slices"
	"time"
)

//go:embed fleet.json
var fleet []byte

//go:embed index.html
var page []byte

//go:embed expected.json
var expected []byte

func evaluate(wasm, data []byte, op uint64) ([]byte, error) {
	if len(data) == 0 || len(data) > 65536 {
		return nil, errors.New("input must be 1 to 65536 bytes")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	rt := wazero.NewRuntimeWithConfig(ctx, wazero.NewRuntimeConfig().WithMemoryLimitPages(512).WithCloseOnContextDone(true))
	defer rt.Close(ctx)
	m, err := rt.Instantiate(ctx, wasm)
	if err != nil {
		return nil, err
	}
	input, run := m.ExportedFunction("input"), m.ExportedFunction("evaluate")
	if input == nil || run == nil || m.ExportedMemory("memory") == nil {
		return nil, errors.New("missing Wasm interface")
	}
	ptr, err := input.Call(ctx, uint64(len(data)))
	if err != nil || len(ptr) != 1 || ptr[0] == 0 || !m.Memory().Write(uint32(ptr[0]), data) {
		return nil, errors.New("invalid input buffer")
	}
	res, err := run.Call(ctx, op)
	if err != nil || len(res) != 1 {
		return nil, errors.New("decision refused")
	}
	result, ok := m.Memory().Read(uint32(res[0]>>32), uint32(res[0]))
	if !ok || len(result) > 65536 || len(result) == 0 || result[0] != '{' {
		return nil, errors.New("invalid result buffer")
	}
	var check struct{ Error string }
	if json.Unmarshal(result, &check) != nil {
		return nil, errors.New("invalid decision")
	}
	if check.Error != "" {
		return nil, errors.New(check.Error)
	}
	return bytes.Clone(result), nil
}

func verify(wasm []byte) ([]byte, error) {
	var plan []byte
	for i := 0; i < 2; i++ {
		var err error
		plan, err = evaluate(wasm, fleet, 0)
		if err != nil {
			return nil, err
		}
		if !bytes.Equal(plan, bytes.TrimSpace(expected)) {
			return nil, errors.New("EV-01 diverged from the reference plan")
		}
	}
	return plan, nil
}

func handler(wasm []byte, ledger bool) http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /{$}", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		w.Header().Set("Content-Security-Policy", "default-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'")
		w.Write(page)
	})
	mux.HandleFunc("GET /fixture", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		w.Write(fleet)
	})
	for path, op := range map[string]uint64{"/sessions": 0, "/schedule": 1} {
		mux.HandleFunc("POST "+path, func(w http.ResponseWriter, r *http.Request) {
			w.Header().Set("Content-Type", "application/json")
			if r.Header.Get("Content-Type") != "application/json" {
				w.WriteHeader(415)
				return
			}
			data, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 65536))
			if err != nil {
				w.WriteHeader(413)
				return
			}
			plan, err := evaluate(wasm, data, op)
			if err != nil {
				w.WriteHeader(422)
				json.NewEncoder(w).Encode(map[string]string{"error": err.Error()})
				return
			}
			w.Write(plan)
		})
	}
	if ledger {
		mux.HandleFunc("GET /ledger", func(w http.ResponseWriter, r *http.Request) {
			w.Header().Set("Content-Type", "application/json")
			w.Write([]byte(`{"scenario":"EV-01","comparison":"disposable recovery test passed"}`))
		})
	}
	return mux
}

func execute(args []string) error {
	exe, err := os.Executable()
	if err != nil {
		return err
	}
	dir := filepath.Dir(exe)
	wasm, err := os.ReadFile(filepath.Join(dir, "dilithium.wasm"))
	if err != nil {
		return err
	}
	switch {
	case slices.Equal(args, []string{"simulate", "--scenario", "fleet"}):
		plan, err := verify(wasm)
		if err != nil {
			return err
		}
		fmt.Println(string(plan))
	case slices.Equal(args, []string{"verify"}):
		plan, err := verify(wasm)
		if err != nil {
			return err
		}
		fmt.Printf("EV-01 offline plan matched twice\nWasm SHA-256 %x\nPlan SHA-256 %x\nProvider and protected proof qualification remain unchecked.\n", sha256.Sum256(wasm), sha256.Sum256(plan))
	case slices.Equal(args, []string{"session"}) || slices.Equal(args, []string{"schedule"}):
		data, err := io.ReadAll(io.LimitReader(os.Stdin, 65537))
		if err != nil {
			return err
		}
		var op uint64
		if args[0] == "schedule" {
			op = 1
		}
		result, err := evaluate(wasm, data, op)
		if err != nil {
			return err
		}
		fmt.Println(string(result))
	case slices.Equal(args, []string{"start"}) || slices.Equal(args, []string{"start", "--with-ledger"}):
		plan, err := verify(wasm)
		if err != nil {
			return err
		}
		if len(args) > 1 {
			if err = compareLedger(dir, plan); err != nil {
				return err
			}
		}
		l, err := net.Listen("tcp", "127.0.0.1:8798")
		if err != nil {
			return err
		}
		defer l.Close()
		fmt.Println("Synthetic session inspector at http://127.0.0.1:8798")
		server := http.Server{Handler: handler(wasm, len(args) > 1), ReadTimeout: 5 * time.Second, WriteTimeout: 10 * time.Second, IdleTimeout: 15 * time.Second}
		return server.Serve(l)
	default:
		return errors.New("usage: dilithium session | schedule | simulate --scenario fleet | verify | start [--with-ledger]")
	}
	return nil
}
func main() {
	if err := execute(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
