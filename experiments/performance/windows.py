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

    def __init__(self):
        self.handles = {}
        self.finished = 0

    def read(self, pid, memory, earliest):
        handle = self.handles.get(pid)
        if not handle:
            handle = w.HANDLE(kernel.OpenProcess(0x410, False, pid))
            check(handle)
            self.handles[pid] = handle
        start, end, cpu = times(handle)
        if start < earliest:
            self.close(pid, 0)
            raise ProcessLookupError
        if end:
            self.close(pid, cpu)
            raise ProcessLookupError
        counters = {}
        if memory:
            info = Memory(c.sizeof(Memory))
            if not psapi.GetProcessMemoryInfo(handle, c.byref(info), info.size):
                error = c.WinError(c.get_last_error())
                _, end, cpu = times(handle)
                if not end:
                    raise error
                self.close(pid, cpu)
                raise ProcessLookupError
            counters = dict(private=info.private, working=info.working)
        return self.snapshot[pid], start, (start - 116444736000000000) / 10000, cpu, counters

    def close(self, pid, cpu):
        self.finished += cpu
        check(kernel.CloseHandle(self.handles.pop(pid)))

    def retire(self, live):
        for pid in self.handles.keys() - live.keys():
            _, end, cpu = times(self.handles[pid])
            self.close(pid, cpu if end else 0)
        return self.finished


def times(handle):
    start, end, system, user = (c.c_ulonglong() for _ in range(4))
    check(kernel.GetProcessTimes(handle, c.byref(start), c.byref(end),
                                 c.byref(system), c.byref(user)))
    return start.value, end.value, (system.value + user.value) / 1e7
