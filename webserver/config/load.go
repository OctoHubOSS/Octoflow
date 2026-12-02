//  Copyright (C) 2026 NodeByte LTD

package config

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"reflect"
	"strings"

	"github.com/joho/godotenv"
	"gopkg.in/yaml.v3"
)

// EnvPrefix is prepended to the upper-cased yaml key of every config field to
// get its environment variable name, e.g. token -> OCTOFLOW_API_TOKEN.
const EnvPrefix = "OCTOFLOW_API_"

// Load builds the config from, in increasing order of precedence:
// the YAML file at path (optional), a .env file in the working directory
// (optional), and the process environment.
//
// The returned bools report whether the YAML file and .env file were found.
func Load(path string) (cfg *Config, foundFile bool, foundDotenv bool, err error) {
	// godotenv.Load never overrides variables already set in the environment.
	if err := godotenv.Load(); err == nil {
		foundDotenv = true
	} else if !errors.Is(err, fs.ErrNotExist) {
		return nil, false, false, fmt.Errorf("could not load .env: %w", err)
	}

	cfg = &Config{}

	data, err := os.ReadFile(path)
	switch {
	case err == nil:
		foundFile = true
		if err := yaml.Unmarshal(data, cfg); err != nil {
			return nil, foundFile, foundDotenv, fmt.Errorf("could not parse %s: %w", path, err)
		}
	case !errors.Is(err, fs.ErrNotExist):
		return nil, false, foundDotenv, fmt.Errorf("could not read %s: %w", path, err)
	}

	applyEnv(cfg, os.LookupEnv)

	return cfg, foundFile, foundDotenv, nil
}

// applyEnv overrides string fields of cfg with OCTOFLOW_API_<YAML_KEY> values.
// Empty values are treated as unset so blank compose/.env entries don't
// clobber the YAML file.
func applyEnv(cfg *Config, lookup func(string) (string, bool)) {
	v := reflect.ValueOf(cfg).Elem()
	t := v.Type()

	for i := 0; i < t.NumField(); i++ {
		field := t.Field(i)
		key, _, _ := strings.Cut(field.Tag.Get("yaml"), ",")
		if key == "" || key == "-" || field.Type.Kind() != reflect.String {
			continue
		}

		if val, ok := lookup(EnvName(key)); ok && strings.TrimSpace(val) != "" {
			v.Field(i).SetString(strings.TrimSpace(val))
		}
	}
}

// EnvName returns the environment variable name for a yaml config key.
func EnvName(key string) string {
	return EnvPrefix + strings.ToUpper(key)
}
