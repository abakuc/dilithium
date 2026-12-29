package main

import (
	"bytes"
	"net/http/httptest"
	"os"
	"testing"
)

func TestInspector(t *testing.T) {
	wasm, err := os.ReadFile("../../out/dilithium.wasm")
	if err != nil {
		t.Fatal(err)
	}
	if _, err = verify(nil); err == nil {
		t.Fatal("runtime missing")
	}
	h := handler(wasm, false)
	for _, test := range []struct {
		method, path string
		input        []byte
		status       int
	}{
		{"GET", "/", nil, 200}, {"GET", "/ledger", nil, 404}, {"GET", "/fixture", nil, 200},
		{"POST", "/sessions", fleet, 200}, {"POST", "/sessions", []byte("{}"), 422},
		{"POST", "/sessions", bytes.Repeat([]byte("!"), 65537), 413},
		{"POST", "/transfers", fleet, 404},
	} {
		r := httptest.NewRequest(test.method, test.path, bytes.NewReader(test.input))
		r.Header.Set("Content-Type", "application/json")
		w := httptest.NewRecorder()
		h.ServeHTTP(w, r)
		if w.Code != test.status {
			t.Fatalf("%s got %d", test.path, w.Code)
		}
		if test.path == "/sessions" && w.Code == 200 && !bytes.Equal(w.Body.Bytes(), bytes.TrimSpace(expected)) {
			t.Fatal("unexpected plan")
		}
	}
}
