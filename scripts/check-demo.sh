#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p target
export COVERAGE_FILE="$PWD/target/python-coverage"
python3 -B -m coverage run --source demo -m unittest discover -s demo
python3 -B -m coverage report --show-missing --fail-under=100
