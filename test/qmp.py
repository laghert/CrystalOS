#!/usr/bin/env python3
"""Sterowanie maszyną testową: zrzuty ekranu, klawiatura i mysz przez QMP.

qmp.py GNIAZDO shot PLIK.png [EKRAN] | click X Y SZER WYS | type TEKST | key tab ret ... | quit
"""
import json
import socket
import sys
import time


class Qmp:
    def __init__(self, path):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.connect(path)
        self.file = self.sock.makefile("rw")
        self.file.readline()
        self.run("qmp_capabilities")

    def run(self, command, **arguments):
        self.file.write(json.dumps({"execute": command, "arguments": arguments}) + "\n")
        self.file.flush()
        while True:
            reply = json.loads(self.file.readline())
            if "return" in reply:
                return reply["return"]
            if "error" in reply:
                raise SystemExit(reply["error"]["desc"])

    def key(self, *codes):
        self.run("send-key", keys=[{"type": "qcode", "data": c} for c in codes])
        time.sleep(0.06)


NAMES = {" ": "spc", "=": "equal", "-": "minus", ".": "dot", "/": "slash", ":": "shift+semicolon", "_": "shift+minus"}


def main():
    qmp = Qmp(sys.argv[1])
    command, args = sys.argv[2], sys.argv[3:]
    if command == "shot":
        qmp.run("screendump", filename=args[0], format="png", **({"device": args[1]} if args[1:] else {}))
    elif command == "click":
        x, y, width, height = map(int, args)
        events = [{"type": "abs", "data": {"axis": a, "value": v * 32767 // s}}
                  for a, v, s in (("x", x, width), ("y", y, height))]
        qmp.run("input-send-event", events=events)
        time.sleep(0.15)
        for down in (True, False):
            qmp.run("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": down}}])
            time.sleep(0.1)
    elif command == "type":
        for char in args[0]:
            code = NAMES.get(char, "shift+" + char.lower() if char.isupper() else char)
            qmp.key(*code.split("+"))
    elif command == "key":
        for code in args:
            qmp.key(*code.split("+"))
    elif command == "resize":
        qmp.run("block_resize", **{"node-name": args[0]}, size=int(args[1]) * 2**30)
    elif command == "cont":
        qmp.run("cont")
    elif command == "wakeup":
        qmp.run("system_wakeup")
    elif command == "status":
        print(qmp.run("query-status"))
    elif command == "quit":
        qmp.run("quit")
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
