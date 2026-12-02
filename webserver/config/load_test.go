//  Copyright (C) 2026 NodeByte LTD

package config

import (
	"os"
	"path/filepath"
	"testing"
)

func TestLoadEnvOverridesYAML(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "api-config.yaml")
	if err := os.WriteFile(path, []byte("token: yaml-tok\nport: \":1\"\napi_url: http://yaml\n"), 0o600); err != nil {
		t.Fatal(err)
	}

	chdir(t, dir) // no .env here
	t.Setenv("OCTOFLOW_API_TOKEN", "env-tok")
	t.Setenv("OCTOFLOW_API_POSTGRES_URL", "postgres://env")
	t.Setenv("OCTOFLOW_API_API_URL", "  ") // blank -> ignored

	cfg, foundFile, foundDotenv, err := Load(path)
	if err != nil {
		t.Fatal(err)
	}
	if !foundFile || foundDotenv {
		t.Fatalf("foundFile=%v foundDotenv=%v", foundFile, foundDotenv)
	}
	if cfg.Token != "env-tok" || cfg.PostgresURL != "postgres://env" || cfg.Port != ":1" || cfg.APIUrl != "http://yaml" {
		t.Fatalf("unexpected config: %+v", cfg)
	}
}

func TestLoadFromDotenvWithoutYAML(t *testing.T) {
	dir := t.TempDir()
	if err := os.WriteFile(filepath.Join(dir, ".env"), []byte("OCTOFLOW_API_TOKEN=dotenv-tok\nOCTOFLOW_API_PORT=:2\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	chdir(t, dir)
	t.Setenv("OCTOFLOW_API_PORT", ":3") // real env beats .env
	t.Cleanup(func() { os.Unsetenv("OCTOFLOW_API_TOKEN") })

	cfg, foundFile, foundDotenv, err := Load(filepath.Join(dir, "missing.yaml"))
	if err != nil {
		t.Fatal(err)
	}
	if foundFile || !foundDotenv {
		t.Fatalf("foundFile=%v foundDotenv=%v", foundFile, foundDotenv)
	}
	if cfg.Token != "dotenv-tok" || cfg.Port != ":3" {
		t.Fatalf("unexpected config: %+v", cfg)
	}
}

// chdir is t.Chdir for Go < 1.24.
func chdir(t *testing.T, dir string) {
	t.Helper()
	prev, err := os.Getwd()
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Chdir(dir); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { os.Chdir(prev) })
}
