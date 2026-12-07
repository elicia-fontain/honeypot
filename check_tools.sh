#!/usr/bin/env bash
for t in python3 pip3 nc curl openssl go docker git; do
  printf '%-8s ' "$t"
  command -v "$t" || echo MISSING
done
if sudo -n true 2>/dev/null; then echo "SUDO: NOPASSWD"; else echo "SUDO: needs password"; fi
