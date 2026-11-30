---
title: "Cut allocations on the read and search paths"
status: NOT STARTED
kind: TASK
priority: MEDIUM
assignee: UNASSIGNED
reporter: USER
created_at: 2026-11-30T00:24:08.003Z
updated_at: 2026-11-30T00:24:08.003Z
---

# Cut allocations on the read and search paths

Backlog (Doug, 2026-11-29). Plain musl builds are 2.6-3x slower than glibc (sprint 18 benchmark: e.g. 1211 vs 413 ms for a keyword search on a 1.1 GB store); musl's allocator is the cause (musl + mimalloc matched glibc). Reduce allocations: decode JSON strings into reusable per-thread buffers (own unescaper over RawValue), normalize into a reusable buffer and skip it when ICU4X's quick check passes, reuse row and collection buffers. Start by counting allocations per search with a counting global allocator. Goal: plain musl within 10% of glibc, or a clear measured gain on glibc.
