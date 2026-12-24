# shellcheck shell=bash disable=SC2034 # The scripts that source it use `arch`.
# To source. Sets `arch` to x64 or arm64, as OBS names them.
#
# Git Bash is an x64 program on ARM too, so `uname -m` does not tell.
if [[ ${PROCESSOR_IDENTIFIER:-} == ARM* || ${PROCESSOR_ARCHITEW6432:-} == ARM64 ]]; then
  arch=arm64
else
  arch=x64
fi
