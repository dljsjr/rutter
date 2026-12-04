---
title: "rutter-lib: a library crate with a designed API, a docs site and rustdoc coverage"
status: NOT STARTED
kind: TASK
priority: MEDIUM
assignee: UNASSIGNED
reporter: USER
created_at: 2026-12-04T17:36:52.276Z
updated_at: 2026-12-04T17:36:52.276Z
---

# rutter-lib: a library crate with a designed API, a docs site and rustdoc coverage

Doug's pitch (2026-12-04): split rutter into a library crate (rutter-lib) with a well-defined public API that the rutter CLI consumes, so that others can build on the rutter core. Couple it with a static-site docs site that follows Diataxis and covers both the library and the binary, and with good rustdoc coverage for docs.rs.

Deferred behind prebuilt binaries for the agent packages, because:
- It needs a first real consumer to shape the API and give the sprint a demo. The sprint playbook rules out extension points for features a later sprint might add, and a public API is a semver promise. Candidates: a native pi tool through pi-napi, or another of Doug's projects.
- It is two or three slices (the library split and API, the docs site, rustdoc coverage), not one. The docs site earns its keep once there is library documentation to organize beside the CLI docs.

Already true today: src/lib.rs makes every module pub, including cli and the text renderers, and docs.rs publishes all of it as rutter's API. Marking the current library as having no stable API is a small change that any sprint can carry.
