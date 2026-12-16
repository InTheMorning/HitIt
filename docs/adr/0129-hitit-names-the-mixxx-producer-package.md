# ADR 0129: HitIt Names The Mixxx Producer Package

## Status

Accepted - 2026-12-15. The publisher session sent the request of publisher
ADR 0053 R-SPLIT-6 on 2026-12-15 (musicindex-live-publisher `afebc9d`). This
session did not read a publisher file.

- Bar: crosses repositories. The publisher repository divides its package
  into three packages, and the HitIt package fields must name the correct
  package. An agent can also make the opposite choice by mistake: it can keep
  only `musicindex-live-publisher`, which does not install
  `mixxx-now-playing` after the division.
- Changes: [ADR 0103](0103-the-linux-packages-and-the-release-workflow.md)
  Decision 6 item 2. The package fields also name
  `musicindex-mixxx-now-playing`.
- Uses: publisher ADR 0053 R-SPLIT-6, as the publisher session sent it.

Terms:

- A **producer package** is a publisher package that gives the program that
  writes the now playing file. This is a term of publisher ADR 0053.

## Context

Before publisher `afebc9d`, one package `musicindex-live-publisher` contained
the publisher, `mixxx-now-playing`, `setup-mixxx-musicindex` and the Mixxx
files. After `afebc9d`, three packages exist:

- `musicindex-live-publisher`: the publisher binary and its units. The Arch
  package is `musicindex-live-publisher-git`.
- `musicindex-mixxx-now-playing`: `mixxx-now-playing`,
  `mixxx-now-playing@.service`, `setup-mixxx-musicindex`, the MIDI files and
  the Mixxx controller files. The Arch package is
  `musicindex-mixxx-now-playing-git`. It provides
  `musicindex-mixxx-now-playing` and `mixxx-now-playing`.
- `musicindex-liquidsoap-now-playing`: the station producer.

The binary names and the installed paths do not change. HitIt controls the
`mixxx-now-playing@` units and calls `setup-mixxx-musicindex` for a Mixxx
show instance ([ADR 0111](0111-show-instances-and-the-producer-switch.md)).

## Decision

1. The PKGBUILD `optdepends` names `musicindex-live-publisher` and
   `musicindex-mixxx-now-playing`. Each entry tells what the Show page
   controls with that package.
2. The `.deb` names `musicindex-live-publisher` and
   `musicindex-mixxx-now-playing` in `Suggests`. The two packages have no
   Debian package on 2026-12-15. When each gets one, it moves to `Recommends`, as
   ADR 0103 Decision 6 states.
3. HitIt does not name `musicindex-liquidsoap-now-playing`. HitIt does not
   start the station producer on the machine of HitIt (publisher ADR 0052
   R-SHOW-4).

### Situational Rules

Each rule of this record is situational. It holds while the publisher
repository has the three packages of publisher ADR 0053.

## Checks

Mechanical:

- `dpkg-deb --field` on a local `.deb` shows the two packages in `Suggests`.
  The ADR 0103 runbook gives the build steps. No test reads the PKGBUILD,
  because the field has no failure record.

Manual:

- On Arch, `pacman -Si hitit-git` after a build shows the two packages in
  "Optional Deps".

## Consequences

- A user who installs only `musicindex-live-publisher-git` sees the Show page
  report "Unit file not found." for the `mixxx-now-playing@` unit. The
  optional dependency names the package that gives that unit.
