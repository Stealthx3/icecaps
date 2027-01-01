# SPDX-License-Identifier: LGPL-2.1-or-later
# hangup.py SOCKET: a server that accepts and closes at once, like one that is just stopping.
import os, socket, sys
p = sys.argv[1]; os.makedirs(os.path.dirname(p), exist_ok=True)
s = socket.socket(socket.AF_UNIX); s.bind(p); s.listen(64)
while True: s.accept()[0].close()
