"""Windows x64 Tool Help snapshot and process counters."""
import ctypes as c
from ctypes import wintypes as w

kernel = c.WinDLL('kernel32', use_last_error=True)
psapi = c.WinDLL('psapi', use_last_error=True)
kernel.CreateToolhelp32Snapshot.restype = kernel.OpenProcess.restype = w.HANDLE


class Entry(c.Structure):
    _fields_ = [('size', w.DWORD), ('usage', w.DWORD), ('pid', w.DWORD),
                ('heap', c.c_size_t), ('module', w.DWORD), ('threads', w.DWORD),
                ('parent', w.DWORD), ('priority', w.LONG), ('flags', w.DWORD),
                ('exe', w.WCHAR * 260)]


class Memory(c.Structure):
    _fields_ = [('size', w.DWORD), ('faults', w.DWORD), ('peak', c.c_size_t),
                ('working', c.c_size_t), ('quotas_and_pagefile', c.c_size_t * 6),
                ('private', c.c_size_t)]


def check(ok):
    if not ok:
        raise c.WinError(c.get_last_error())


class Windows:
    def parents(self):
        snapshot = w.HANDLE(kernel.CreateToolhelp32Snapshot(2, 0))
        check(snapshot.value != w.HANDLE(-1).value)
        try:
            item = Entry(c.sizeof(Entry))
            check(kernel.Process32FirstW(snapshot, c.byref(item)))
            result = {}
            while True:
                result[item.pid] = item.parent
                if not kernel.Process32NextW(snapshot, c.byref(item)):
                    check(c.get_last_error() == 18)
                    self.snapshot = result
                    return result
        finally:
            kernel.CloseHandle(snapshot)

    def read(self, pid):
        handle = w.HANDLE(kernel.OpenProcess(0x410, False, pid))
        check(handle)
        try:
            start, end, system, user = (c.c_ulonglong() for _ in range(4))
            check(kernel.GetProcessTimes(handle, c.byref(start), c.byref(end),
                                         c.byref(system), c.byref(user)))
            memory = Memory(c.sizeof(Memory))
            check(psapi.GetProcessMemoryInfo(handle, c.byref(memory), memory.size))
            wall = (start.value - 116444736000000000) / 10000
            return (self.snapshot[pid], start.value, wall, (system.value + user.value) / 1e7,
                    dict(private=memory.private, working=memory.working))
        finally:
            kernel.CloseHandle(handle)
