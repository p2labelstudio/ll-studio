#!/usr/bin/env python3
"""A USB label printer that exists only in software, for testing without one.

    sudo python3 tools/linux/usb_printer.py arrived.prn

It plugs itself into the kernel's virtual USB port (vhci_hcd, part of USB/IP), so Linux's own
printer driver (usblp) finds it and makes /dev/usb/lp0. What is printed goes into the file. The
printer is unplugged when this ends. Protocol: Documentation/usb/usbip_protocol.rst in Linux.
"""
import socket
import struct
import subprocess
import sys

VENDOR, PRODUCT, SERIAL = 0x2D37, 0x83D7, "A177"
DEVICE_ID = b"MFG:Test;MDL:TSPL-1;CMD:TSPL;CLS:PRINTER;"
PORTS = "/sys/devices/platform/vhci_hcd.0"
SUBMIT, UNLINK, SUBMITTED, UNLINKED = 1, 2, 3, 4
HIGH_SPEED = 3
STALL, UNLINKED_STATUS = -32, -104

DEVICE = struct.pack("<BBHBBBBHHHBBBB", 18, 1, 0x200, 0, 0, 0, 64, VENDOR, PRODUCT, 0x100, 1, 2, 3, 1)
CONFIGURATION = (
    struct.pack("<BBHBBBBB", 9, 2, 32, 1, 1, 0, 0xC0, 0)
    # A printer (class 7, 1) that also answers (protocol 2), with one pipe each way.
    + struct.pack("<BBBBBBBBB", 9, 4, 0, 0, 2, 7, 1, 2, 0)
    + struct.pack("<BBBBHB", 7, 5, 0x01, 2, 512, 0)
    + struct.pack("<BBBBHB", 7, 5, 0x82, 2, 512, 0)
)


def text(index):
    if index == 0:
        return struct.pack("<BBH", 4, 3, 0x409)
    raw = {1: "Test", 2: "TSPL-1", 3: SERIAL}[index].encode("utf-16-le")
    return struct.pack("<BB", len(raw) + 2, 3) + raw


def control(setup):
    """The answer to a request on pipe 0, or None for one the printer does not know."""
    kind, request, value, _, length = struct.unpack("<BBHHH", setup)
    if (kind, request) == (0x80, 6):  # descriptors
        what = {1: lambda: DEVICE, 2: lambda: CONFIGURATION, 3: lambda: text(value & 0xFF)}.get(value >> 8)
        return what()[:length] if what else None
    if (kind, request) == (0x80, 0):  # status: has its own power
        return b"\x01\x00"[:length]
    if (kind, request) == (0xA1, 0):  # printer: its IEEE 1284 id
        return (struct.pack(">H", len(DEVICE_ID) + 2) + DEVICE_ID)[:length]
    if (kind, request) == (0xA1, 1):  # printer: port status, "selected, no error"
        return b"\x18"[:length]
    if kind & 0x80 == 0:  # address, configuration, reset
        return b""
    return None


def read(line, size):
    data = b""
    while len(data) < size:
        part = line.recv(size - len(data))
        if not part:
            raise EOFError
        data += part
    return data


def serve(line, out):
    while True:
        head = read(line, 48)
        command, number, _, incoming, pipe = struct.unpack(">5I", head[:20])
        if command == UNLINK:
            line.sendall(struct.pack(">5Ii24x", UNLINKED, number, 0, 0, 0, UNLINKED_STATUS))
            continue
        assert command == SUBMIT, command
        length = struct.unpack(">i", head[24:28])[0]
        data = b"" if incoming else read(line, length)
        if pipe == 0:
            answer = control(head[40:48])
        elif incoming:
            continue  # it has nothing to say: the kernel waits until it asks no more
        else:
            out.write(data)
            out.flush()
            answer = b""
        status = STALL if answer is None else 0
        answer = answer or b""
        size = len(answer) if incoming else len(data)
        line.sendall(struct.pack(">5I5i8x", SUBMITTED, number, 0, 0, 0, status, size, 0, 0, 0) + answer)


def main():
    subprocess.run(["modprobe", "-a", "vhci_hcd", "usblp"], check=True)
    ours, kernels = socket.socketpair(socket.AF_UNIX, socket.SOCK_STREAM)
    with open(sys.argv[1], "wb") as out:
        with open(PORTS + "/attach", "w") as attach:
            attach.write(f"0 {kernels.fileno()} {1 << 16 | 2} {HIGH_SPEED}")
        kernels.close()
        try:
            serve(ours, out)
        except (EOFError, ConnectionResetError, KeyboardInterrupt):
            pass


if __name__ == "__main__":
    main()
