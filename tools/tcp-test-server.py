#!/usr/bin/env python3
"""Tiny one-shot host TCP server for the POSIX socket smoke test."""
import socket
import sys
import threading

port = int(sys.argv[1]) if len(sys.argv) > 1 else 18080

def udp_echo():
    udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    udp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    udp.bind(("0.0.0.0", 19000))
    for _ in range(4):
        data, address = udp.recvfrom(256)
        udp.sendto(data, address)
    udp.close()

threading.Thread(target=udp_echo, daemon=True).start()

server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
server.bind(("127.0.0.1", port))
server.listen(4)
for _ in range(4):
    connection, _address = server.accept()
    try:
        while True:
            chunk = connection.recv(128)
            if not chunk:
                break
        connection.sendall(b"capax-net-ok\n")
    finally:
        connection.close()
