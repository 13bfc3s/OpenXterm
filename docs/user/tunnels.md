# Tunnels

A session's port forwards are written one per line in the session editor:

```text
local 8080 localhost 80        # this computer's 127.0.0.1:8080 → server-side localhost:80
remote 9000 localhost 3000     # server's 127.0.0.1:9000 → this computer's localhost:3000
dynamic 1080                   # a SOCKS proxy on 127.0.0.1:1080, through the server
local 0.0.0.0:8080 db 5432     # an explicit bind address
```

Without a bind address a forward listens on `127.0.0.1` only.

## Running them

**Tunneling** on the toolbar (Tools › Port Forwarding) lists every session that has forwards. Each has
**Start**, **Stop** and **Restart**, a status (stopped, connecting, up,
down) shown by shape and word as well as colour, and a line per forward
saying where it really listens ("listening on 127.0.0.1:8080", or
"listening on 0.0.0.0:8080" for one bound to every address). **Start when
OpenXterm opens** brings it up at launch, unless other computers could use it
(below).

A tunnel is its own `ssh -N` process, separate from the session's terminal.
If it drops, it reconnects after 2 s, then 4 s, 8 s and so on up to a minute
while it keeps failing; once it has stayed up for 30 s, the next drop starts
again at 2 s. If the server refuses a
forward, the tunnel ends with the reason ("port 8080 on this computer is
already in use by another program", "the server would not listen on port
9000 (in use there, or not allowed)").

Edit a running tunnel's session and its row says the forwards changed;
**Restart** applies them. Delete or rename the session, or remove its last
forward, and its tunnel stops.

## Exposure

A forward bound to anything but loopback can be used by other machines. The
Tunneling window says so, in words ("anyone who can reach it there can
connect to … through …"), and asks you to confirm before starting it.

Such a tunnel is not started at launch even when marked to: there is no one
to confirm it then, and the session may have been imported or edited since it
was marked. It is held back with a notice ("Did not start the tunnel for '…'
at launch: other computers could use it"), to be started from Tunneling.

## Teardown

Stopping, restarting or quitting ends the tunnel's process. If OpenXterm
itself dies (a crash, a logout), the kernel ends its tunnels with it.
