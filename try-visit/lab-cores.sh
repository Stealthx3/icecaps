#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Either guest: keeps a core file of every process that crashes until the next restart, also of one in a container: a pipe
# is run by the guest itself, and no size limit applies to it. Files go to /var/tmp/cores, emptied here.
# Checks itself with a process it aborts.
set -euo pipefail
sudo rm -rf /var/tmp/cores; sudo mkdir -m 777 /var/tmp/cores
printf '#!/bin/sh\numask 022; exec /bin/cat > "/var/tmp/cores/$1.$2.$3"\n' | sudo tee /usr/local/sbin/keep-core > /dev/null; sudo chmod 755 /usr/local/sbin/keep-core
echo '|/usr/local/sbin/keep-core %e %p %s' | sudo tee /proc/sys/kernel/core_pattern > /dev/null
sh -c 'kill -ABRT $$' || true; sleep 1
[ -n "$(find /var/tmp/cores -type f -size +0 | head -1)" ] && { sudo find /var/tmp/cores -type f -delete; echo "cores: on"; } || { echo "cores: FAIL"; exit 1; }
