#!/usr/bin/env python3
"""Polecenie na konsoli szeregowej maszyny testowej.

serial.py GNIAZDO 'polecenie' [limit sekund]   czeka na zakończenie polecenia i wypisuje wynik
serial.py GNIAZDO --wait [limit sekund]        czeka, aż konsola zacznie odpowiadać
"""
import re
import socket
import sys
import time

waiting = sys.argv[2] == "--wait"
command = "true" if waiting else sys.argv[2]
limit = float(sys.argv[3]) if len(sys.argv) > 3 else 30
# Znaczniki sklejane przez powłokę, żeby echo wpisanego polecenia ich nie zawierało.
line = "stty -echo cols 180; echo START''TU; { %s\n}; echo; echo KONIEC''TU $?; stty echo\n" % command
end = time.time() + limit
data = b""
while time.time() < end:
    try:
        sock = socket.socket(socket.AF_UNIX)
        sock.connect(sys.argv[1])
        break
    except OSError:
        time.sleep(1)
else:
    sys.exit("brak gniazda konsoli")
sock.settimeout(0.5)
sent = 0.0
while time.time() < end:
    if not sent or (waiting and time.time() - sent > 5):
        sock.sendall(b"\n" + line.encode())
        sent = time.time()
    try:
        data += sock.recv(65536)
    except TimeoutError:
        continue
    text = re.sub(r"\x1b(\][^\x07\x1b]*(\x07|\x1b\\)|P[^\x1b]*\x1b\\|\[[0-9;?!]*[a-zA-Z]|[78])", "", data.decode(errors="replace"))
    done = re.search(r"STARTTU\r?\n(.*?)\r?\nKONIECTU (\d+)", text, re.S)
    if done:
        if not waiting:
            print(done[1].replace("\r", ""))
        sys.exit(int(done[2]))
print(data.decode(errors="replace")[-3000:], file=sys.stderr)
sys.exit("przekroczony czas")
