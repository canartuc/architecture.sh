#!/bin/sh
set -eu
exec "$@" -C instrument-coverage -C link-dead-code
